use anyhow::{bail, Context, Result};
use std::fs::File;
use std::path::PathBuf;
use tempfile::TempDir;

use ::tar::Archive as TarArchive;
use crate::baler_toml::{BalerToml, ModuleSource};
use crate::lockfile;
#[cfg(feature = "network")]
use crate::repo::{Host, Repo};
use crate::ops::module_graph::ModuleFetcher;

use super::archive::install_from_tar;

/// GitHub's tarball endpoint for a repo, at `git_ref` if given, else
/// the default branch. Shared by `--git` installs and by
/// `[dependencies.baler]` entries with a `git` key.
#[cfg(feature = "network")]
fn github_tarball_url(user: &str, repo: &str, git_ref: Option<&str>) -> String {
    match git_ref {
        Some(r) => format!("https://api.github.com/repos/{user}/{repo}/tarball/{r}"),
        None => format!("https://api.github.com/repos/{user}/{repo}/tarball"),
    }
}

/// The archive to download for a repository, from whichever host it is on.
#[cfg(feature = "network")]
fn tarball_url(repo: &Repo, git_ref: Option<&str>) -> String {
    match repo.host {
        Host::GitHub => {
            let (user, name) = repo.path.split_once('/').expect("a GitHub path has an owner and a repo");
            github_tarball_url(user, name, git_ref)
        }
        Host::GitLab => super::gitlab::tarball_url(repo, git_ref),
    }
}

#[cfg(feature = "network")]
pub(super) fn install_from_github(url: &str, module_dir: Option<&str>, git_ref: Option<&str>, install_deps: bool, extras: bool) -> Result<()> {
    let repo = Repo::parse(url)?;
    let tarball_url = tarball_url(&repo, git_ref);
    match git_ref {
        Some(r) => println!("Fetching {}@{}...", repo.path, r),
        None => println!("Fetching {} (default branch)...", repo.path),
    }
    fetch_and_install(&tarball_url, module_dir, install_deps, extras)
}

#[cfg(not(feature = "network"))]
pub(super) fn install_from_github(_url: &str, _module_dir: Option<&str>, _git_ref: Option<&str>, _install_deps: bool, _extras: bool) -> Result<()> {
    bail!(
        "Installing from a repository requires the 'network' feature.\n\
         Rebuild with: cargo build --features network"
    )
}

/// `--url`'s handler: it points at an already-bundled baler archive
/// (a GitHub Release asset produced by `baler bundle`, say), not a
/// raw source tree, unlike --git there's no repo to extract, navigate,
/// or re-bundle, so no --module-dir concept applies here either. Just
/// download and install directly, the same path a local
/// `--path foo.tar.gz` already takes.
///
/// Only `.tar.gz` is supported, the one format `baler bundle`
/// produces. Checked up front, same as `--path` already does, so a
/// `.zip`, an HTML redirect page, or anything else fails with a clear
/// message here instead of a raw gzip-decoding error surfacing later
/// deep inside `tar::read_toml`.
#[cfg(feature = "network")]
pub(super) fn download_and_install(url: &str, install_deps: bool, extras: bool) -> Result<()> {
    if !url.ends_with(".tar.gz") {
        bail!(
            "--url expects a .tar.gz archive, the format `baler bundle` produces, got '{url}'."
        );
    }

    let tmp = TempDir::new().context("Failed to create temp directory")?;
    let tarball_path = tmp.path().join("module.tar.gz");
    download_file(url, &tarball_path)
        .with_context(|| format!("Failed to download {url}"))?;
    install_from_tar(&tarball_path, install_deps, None, extras)
}

#[cfg(not(feature = "network"))]
pub(super) fn download_and_install(_url: &str, _install_deps: bool, _extras: bool) -> Result<()> {
    bail!(
        "Installing from a URL requires the 'network' feature.\n\
         Rebuild with: cargo build --features network"
    )
}

#[cfg(feature = "network")]
fn fetch_and_install(url: &str, module_dir: Option<&str>, install_deps: bool, extras: bool) -> Result<()> {
    let tmp = TempDir::new().context("Failed to create temp directory")?;
    let tarball_path = tmp.path().join("source.tar.gz");

    download_file(url, &tarball_path)
        .with_context(|| format!("Failed to download {url}"))?;

    let extract_dir = tmp.path().join("extracted");
    std::fs::create_dir_all(&extract_dir)
        .context("Failed to create extraction directory")?;

    extract_tarball(&tarball_path, &extract_dir)
        .context("Failed to extract tarball")?;

    let extracted_root = find_single_subdir(&extract_dir)
        .context("Could not find module directory in downloaded archive")?;

    let project_root = match module_dir {
        Some(dir) => extracted_root.join(dir),
        None => extracted_root,
    };

    if !project_root.exists() {
        match module_dir {
            Some(dir) => bail!("Directory '{}' not found in the downloaded archive", dir),
            None => bail!("Extracted archive root does not exist"),
        }
    }

    if !project_root.join("baler.toml").exists() {
        bail!(
            "No baler.toml found at {}. This source is not a baler module.",
            project_root.display()
        );
    }

    let lock = lockfile::read(&project_root).with_context(|| {
        format!("Failed to read baler.lock in {}", project_root.display())
    })?;

    let output_path = tmp.path().join("module.tar.gz");
    crate::ops::bundle::bundle_to(&project_root, &output_path)
        .context("Failed to bundle downloaded module")?;

    install_from_tar(&output_path, install_deps, lock.as_ref(), extras)
}

/// The real ModuleFetcher used by resolve_transitive() outside of
/// tests, for `[dependencies.baler]` entries with a `git` or `url`
/// key. `git` understands github.com and gitlab.com URLs, same as
/// `baler install --git`.
#[cfg(feature = "network")]
pub struct GitHubFetcher;

#[cfg(feature = "network")]
impl ModuleFetcher for GitHubFetcher {
    fn fetch(&self, source: &ModuleSource) -> Result<BalerToml> {
        Ok(self.fetch_pinned(source)?.0)
    }

    fn fetch_pinned(&self, source: &ModuleSource) -> Result<(BalerToml, Option<String>)> {
        let tmp = TempDir::new().context("Failed to create temp directory")?;

        match source {
            ModuleSource::Git { url, git_ref, module_dir } => {
                let repo = Repo::parse(url)?;
                let tarball_url = tarball_url(&repo, git_ref.as_deref());

                let tarball_path = tmp.path().join("repo.tar.gz");
                download_file(&tarball_url, &tarball_path)
                    .with_context(|| format!("Failed to download module source '{source}'"))?;

                let extract_dir = tmp.path().join("extracted");
                std::fs::create_dir_all(&extract_dir)
                    .context("Failed to create extraction directory")?;
                extract_tarball(&tarball_path, &extract_dir)
                    .context("Failed to extract tarball")?;

                let extracted_root = find_single_subdir(&extract_dir)
                    .context("Could not find module directory in downloaded archive")?;
                let rev = commit_from_dir_name(&extracted_root);

                let project_root = match module_dir {
                    Some(sub) => extracted_root.join(sub),
                    None => extracted_root,
                };

                let toml = BalerToml::from_dir(&project_root).with_context(|| {
                    format!("Module source '{source}' does not contain a valid baler.toml")
                })?;
                Ok((toml, rev))
            }
            ModuleSource::Url(url) => {
                if !url.ends_with(".tar.gz") {
                    bail!("A module `url` must be a .tar.gz archive, got '{url}'.");
                }

                let tarball_path = tmp.path().join("module.tar.gz");
                download_file(url, &tarball_path)
                    .with_context(|| format!("Failed to download module source '{source}'"))?;

                let toml = crate::formats::tar::read_toml(&tarball_path).with_context(|| {
                    format!("Module source '{source}' does not contain a valid baler.toml")
                })?;
                Ok((toml, None))
            }
        }
    }
}

/// GitHub names the top directory of a tarball `<owner>-<repo>-<commit>`,
/// where the commit is the abbreviated SHA the request resolved to.
#[cfg(feature = "network")]
fn commit_from_dir_name(dir: &PathBuf) -> Option<String> {
    let name = dir.file_name()?.to_str()?;
    let commit = name.rsplit('-').next()?;
    let is_commit = (7..=40).contains(&commit.len()) && commit.chars().all(|c| c.is_ascii_hexdigit());
    is_commit.then(|| commit.to_owned())
}

#[cfg(not(feature = "network"))]
pub struct GitHubFetcher;

#[cfg(not(feature = "network"))]
impl ModuleFetcher for GitHubFetcher {
    fn fetch(&self, _source: &ModuleSource) -> Result<BalerToml> {
        bail!(
            "GitHub module fetching requires the 'network' feature.\n\
             Rebuild with: cargo build --features network"
        )
    }
}

#[cfg(feature = "network")]
fn download_file(url: &str, dest: &PathBuf) -> Result<()> {
    let mut request = reqwest::blocking::Client::new()
        .get(url)
        .header("User-Agent", "baler");
    // Only GitHub's and GitLab's own APIs get a token, never an arbitrary
    // `--url` host.
    let has_token = if let Some(token) = crate::cran::client::git::token_for(url) {
        request = request.bearer_auth(token);
        true
    } else if let Some(token) = super::gitlab::token_for(url) {
        request = request.header("PRIVATE-TOKEN", token);
        true
    } else {
        false
    };
    let response = request
        .send()
        .with_context(|| format!("HTTP request failed: {url}"))?;

    let status = response.status();
    if !status.is_success() {
        if crate::cran::client::git::is_github_api_url(url) {
            match status.as_u16() {
                404 if !has_token => bail!(
                    "{url} was not found. Check the repository and the ref, and set \
                     GITHUB_TOKEN (or GH_TOKEN) if the repository is private."
                ),
                403 | 429 if !has_token => bail!(
                    "GitHub refused {url} (HTTP {status}), most likely its rate limit for \
                     anonymous requests. Set GITHUB_TOKEN (or GH_TOKEN) to raise it."
                ),
                _ => {}
            }
        }
        if super::gitlab::is_api_url(url) {
            match status.as_u16() {
                404 if !has_token => bail!(
                    "{url} was not found. Check the project and the ref, and set \
                     GITLAB_TOKEN if the project is private."
                ),
                401 | 403 if !has_token => bail!(
                    "GitLab refused {url} (HTTP {status}). Set GITLAB_TOKEN if the project is private."
                ),
                _ => {}
            }
        }
        bail!("HTTP {} from {}", status, url);
    }

    let bytes = response.bytes().context("Failed to read response bytes")?;
    std::fs::write(dest, &bytes)
        .with_context(|| format!("Failed to write to {}", dest.display()))?;

    Ok(())
}

fn extract_tarball(tarball_path: &PathBuf, dest: &PathBuf) -> Result<()> {
    let file = File::open(tarball_path)
        .with_context(|| format!("Failed to open: {}", tarball_path.display()))?;

    let gz = flate2::read::GzDecoder::new(file);
    let mut archive = TarArchive::new(gz);

    archive
        .unpack(dest)
        .with_context(|| format!("Failed to unpack to {}", dest.display()))?;

    Ok(())
}

fn find_single_subdir(dir: &PathBuf) -> Result<PathBuf> {
    let entries: Vec<_> = std::fs::read_dir(dir)
        .with_context(|| format!("Failed to read: {}", dir.display()))?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .collect();

    match entries.len() {
        0 => bail!("Extracted archive is empty"),
        1 => Ok(entries.into_iter().next().unwrap().path()),
        _ => bail!("Expected one top-level directory in archive, found multiple"),
    }
}
