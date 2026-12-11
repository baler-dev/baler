//! Where a module repository lives.
//!
//! A repository is written as a short form, `gh:owner/repo` for GitHub or
//! `gl:group/project` for GitLab, or as the full URL. Both name the same
//! thing, and [`normalize`] turns the short form into the URL, so the rest
//! of baler (the lock, the module graph) only ever sees URLs.

use anyhow::{bail, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Host {
    GitHub,
    GitLab,
}

const HOSTS: [Host; 2] = [Host::GitHub, Host::GitLab];

impl Host {
    pub fn name(self) -> &'static str {
        match self {
            Host::GitHub => "GitHub",
            Host::GitLab => "GitLab",
        }
    }

    pub fn domain(self) -> &'static str {
        match self {
            Host::GitHub => "github.com",
            Host::GitLab => "gitlab.com",
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            Host::GitHub => "gh:",
            Host::GitLab => "gl:",
        }
    }

    fn example(self) -> &'static str {
        match self {
            Host::GitHub => "gh:owner/repo",
            Host::GitLab => "gl:group/project",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    pub host: Host,
    /// `owner/repo` on GitHub, `group/project` or `group/subgroup/project`
    /// on GitLab.
    pub path: String,
}

/// True when `spec` is written in the short form.
pub fn has_prefix(spec: &str) -> bool {
    HOSTS.iter().any(|host| spec.trim().starts_with(host.prefix()))
}

/// The full URL for a short form, and `spec` unchanged for anything else.
pub fn normalize(spec: &str) -> Result<String> {
    if has_prefix(spec) {
        Ok(Repo::parse(spec)?.url())
    } else {
        Ok(spec.to_owned())
    }
}

impl Repo {
    /// Reads the short form or a github.com or gitlab.com URL. A trailing
    /// slash or `.git` is dropped.
    pub fn parse(spec: &str) -> Result<Self> {
        let spec = spec.trim();
        for host in HOSTS {
            if let Some(path) = spec.strip_prefix(host.prefix()) {
                return Self::new(host, path, spec);
            }
            for scheme in ["https://", "http://"] {
                let start = format!("{scheme}{}/", host.domain());
                if let Some(path) = spec.strip_prefix(start.as_str()) {
                    return Self::new(host, path, spec);
                }
            }
        }
        bail!(
            "'{spec}' is not a GitHub or GitLab repository. \
             Use gh:owner/repo, gl:group/project, or a github.com or gitlab.com URL."
        )
    }

    fn new(host: Host, path: &str, spec: &str) -> Result<Self> {
        let path = path.trim_end_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        let segments: Vec<&str> = path.split('/').collect();
        let named = segments.iter().all(|s| !s.is_empty() && !s.contains(char::is_whitespace));
        let right_depth = match host {
            Host::GitHub => segments.len() == 2,
            Host::GitLab => segments.len() >= 2,
        };
        if !named || !right_depth {
            bail!("'{spec}' should look like {}", host.example());
        }
        Ok(Self { host, path: path.to_owned() })
    }

    pub fn url(&self) -> String {
        format!("https://{}/{}", self.host.domain(), self.path)
    }
}
