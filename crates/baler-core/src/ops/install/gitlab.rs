//! GitLab's repository archive, the counterpart of GitHub's tarball API.
//!
//! Only gitlab.com is reached, and the token is sent nowhere else.

use crate::repo::Repo;

const HOST: &str = "gitlab.com";

/// The archive of a project at `git_ref`, else at its default branch.
/// GitLab names a project by its whole path, so the slashes in
/// `group/subgroup/project` are percent-encoded into one segment.
pub fn tarball_url(repo: &Repo, git_ref: Option<&str>) -> String {
    let base = format!("https://{HOST}/api/v4/projects/{}/repository/archive.tar.gz", encode(&repo.path));
    match git_ref {
        Some(r) => format!("{base}?sha={}", encode(r)),
        None => base,
    }
}

/// Whether `url` is a request to GitLab's API over HTTPS, the only place a
/// token is ever sent. Like GitHub's check, the host has to be exactly
/// gitlab.com, so a look-alike host, user info or plain `http` all fail.
pub fn is_api_url(url: &str) -> bool {
    match reqwest::Url::parse(url) {
        Ok(parsed) => {
            parsed.scheme() == "https"
                && parsed.host_str() == Some(HOST)
                && parsed.path().starts_with("/api/v4/")
                && parsed.username().is_empty()
                && parsed.password().is_none()
        }
        Err(_) => false,
    }
}

/// `GITLAB_TOKEN` when `url` is GitLab's API, and nothing for any other URL.
pub fn token_for(url: &str) -> Option<String> {
    if !is_api_url(url) {
        return None;
    }
    std::env::var("GITLAB_TOKEN").ok().filter(|token| !token.is_empty())
}

fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(path: &str) -> Repo {
        Repo::parse(&format!("gl:{path}")).unwrap()
    }

    #[test]
    fn the_project_path_is_one_encoded_segment() {
        assert_eq!(
            tarball_url(&repo("group/project"), None),
            "https://gitlab.com/api/v4/projects/group%2Fproject/repository/archive.tar.gz"
        );
        assert_eq!(
            tarball_url(&repo("group/sub/project"), None),
            "https://gitlab.com/api/v4/projects/group%2Fsub%2Fproject/repository/archive.tar.gz"
        );
    }

    #[test]
    fn a_ref_goes_in_the_sha_query_and_is_encoded() {
        assert_eq!(
            tarball_url(&repo("group/project"), Some("v1.0")),
            "https://gitlab.com/api/v4/projects/group%2Fproject/repository/archive.tar.gz?sha=v1.0"
        );
        assert!(tarball_url(&repo("group/project"), Some("feature/x")).ends_with("?sha=feature%2Fx"));
    }

    #[test]
    fn only_gitlabs_own_api_is_an_api_url() {
        assert!(is_api_url("https://gitlab.com/api/v4/projects/a%2Fb/repository/archive.tar.gz"));
        for url in [
            "http://gitlab.com/api/v4/projects/a%2Fb/repository/archive.tar.gz",
            "https://gitlab.com.example.org/api/v4/projects/a%2Fb/repository/archive.tar.gz",
            "https://user@gitlab.com/api/v4/projects/a%2Fb/repository/archive.tar.gz",
            "https://gitlab.com/group/project/-/archive/main/project-main.tar.gz",
            "https://example.org/gitlab.com/api/v4/x",
        ] {
            assert!(!is_api_url(url), "{url}");
        }
    }

    #[test]
    fn no_token_is_offered_for_another_host() {
        assert!(token_for("https://example.org/api/v4/projects/a%2Fb/repository/archive.tar.gz").is_none());
    }
}
