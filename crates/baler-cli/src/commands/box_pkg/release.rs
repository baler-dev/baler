//! Talks to GitHub Releases: finds a release, downloads its files, and checks
//! them against the SHA-256 file published next to each archive.

use std::fmt;
use std::fs::File;
use std::path::{Component, Path};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use baler_core::cran::client::git::token_for;
use flate2::read::GzDecoder;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tar::Archive;

const DEFAULT_API: &str = "https://api.github.com";
const REPO: &str = "baler-dev/baler";
/// The {box} builds have a release of their own, `box-v<version>`, which is not
/// a baler release. Which one baler installs when no tag is given is not kept
/// in baler. A release called `box-current` holds a small file, `box-tag.txt`,
/// with the tag of that build, and the `Promote box` workflow is what moves it.
const POINTER_TAG: &str = "box-current";
const POINTER_FILE: &str = "box-tag.txt";

/// Points the release lookup at another API root, such as a mirror or a test
/// server. The GitHub token is only ever sent to `api.github.com`, so this
/// cannot be used to hand it to another host.
const API_ENV: &str = "BALER_RELEASE_API";

#[derive(Debug, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
}

impl Release {
    pub fn find(&self, name: &str) -> Option<&ReleaseAsset> {
        self.assets.iter().find(|asset| asset.name == name)
    }
}

/// An error that a second attempt can fix. The {box} files on a release can be
/// replaced by a refresh (the bundle and its checksum go up first, the source
/// file last), so a download that starts just before that can find its file
/// gone, or fetch an archive and a checksum from two different generations.
#[derive(Debug)]
pub struct Retryable(pub String);

impl fmt::Display for Retryable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Retryable {}

/// An answer other than success, kept as a type so callers can tell a 404
/// from other failures without reading the message.
#[derive(Debug)]
struct HttpStatus {
    code: u16,
    url: String,
}

impl fmt::Display for HttpStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HTTP {} from {}", self.code, self.url)
    }
}

impl std::error::Error for HttpStatus {}

fn is_not_found(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<HttpStatus>()
        .is_some_and(|status| status.code == 404)
}

/// A tag ends up in a URL, so it is held to the characters tags are made of.
pub fn check_tag(tag: &str) -> Result<()> {
    let ok = !tag.is_empty()
        && tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if !ok {
        bail!("'{tag}' is not a release tag. Tags hold letters, digits, '.', '_' and '-'.");
    }
    Ok(())
}

fn client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .user_agent("baler")
        .timeout(Duration::from_secs(300))
        .build()
        .context("Failed to build HTTP client")
}

fn api_root() -> String {
    match std::env::var(API_ENV) {
        Ok(root) if !root.is_empty() => root.trim_end_matches('/').to_owned(),
        _ => DEFAULT_API.to_owned(),
    }
}

fn send(url: &str, accept: Option<&str>) -> Result<reqwest::blocking::Response> {
    let mut request = client()?.get(url);
    if let Some(accept) = accept {
        request = request.header("Accept", accept);
    }
    let has_token = match token_for(url) {
        Some(token) => {
            request = request.bearer_auth(token);
            true
        }
        None => false,
    };
    let response = request
        .send()
        .with_context(|| format!("Failed to reach {url}"))?;
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    match status.as_u16() {
        403 | 429 if !has_token => bail!(
            "GitHub refused {url} (HTTP {status}), most likely its rate limit for anonymous \
             requests. Set GITHUB_TOKEN (or GH_TOKEN) to raise it."
        ),
        code => Err(anyhow::Error::new(HttpStatus {
            code,
            url: url.to_owned(),
        })),
    }
}

/// The release tagged `tag`, or None when there is no such release.
fn fetch_tagged(tag: &str) -> Result<Option<Release>> {
    let url = format!("{}/repos/{REPO}/releases/tags/{tag}", api_root());
    let response = match send(&url, Some("application/vnd.github+json")) {
        Ok(response) => response,
        Err(e) if is_not_found(&e) => return Ok(None),
        Err(e) => return Err(e),
    };
    response
        .json::<Release>()
        .map(Some)
        .with_context(|| format!("GitHub answered {url} with something that is not a release"))
}

/// The tag that the `box-current` release points to.
fn default_tag() -> Result<String> {
    let Some(pointer) = fetch_tagged(POINTER_TAG)? else {
        bail!(
            "{REPO} has no release tagged '{POINTER_TAG}', which says which {{box}} build to \
             install. Pass --tag <tag> to choose one, such as box-v<version>."
        );
    };
    let Some(file) = pointer.find(POINTER_FILE) else {
        bail!(
            "The '{POINTER_TAG}' release has no {POINTER_FILE}, so it does not say which {{box}} \
             build to install. Pass --tag <tag> to choose one."
        );
    };
    let tag = download_text(&file.browser_download_url)?.trim().to_owned();
    check_tag(&tag).map_err(|e| {
        anyhow::anyhow!("{POINTER_FILE} on the '{POINTER_TAG}' release is not usable. {e}")
    })?;
    Ok(tag)
}

/// The release tagged `tag`, or the {box} build that `box-current` points to.
pub fn fetch_release(tag: Option<&str>) -> Result<Release> {
    let tag = match tag {
        Some(tag) => tag.to_owned(),
        None => default_tag()?,
    };
    match fetch_tagged(&tag)? {
        Some(release) => Ok(release),
        None => bail!("{REPO} has no release tagged '{tag}'."),
    }
}

/// A release file that is gone is the sign of a refresh in progress, so it is
/// worth a second attempt rather than a failure.
fn send_asset(url: &str) -> Result<reqwest::blocking::Response> {
    send(url, None).map_err(|e| {
        if is_not_found(&e) {
            anyhow::Error::new(Retryable(format!("{url} is gone from the release")))
        } else {
            e
        }
    })
}

pub fn download_text(url: &str) -> Result<String> {
    send_asset(url)?
        .text()
        .with_context(|| format!("Failed to read {url}"))
}

pub fn download_file(url: &str, dest: &Path) -> Result<()> {
    let mut response = send_asset(url)?;
    let mut file = File::create(dest)
        .with_context(|| format!("Failed to create {}", dest.display()))?;
    response
        .copy_to(&mut file)
        .with_context(|| format!("Failed to download {url}"))?;
    Ok(())
}

/// The hash of `name` in a checksum file, whose lines hold a hash and then a
/// file name, the format `sha256sum` writes.
pub fn checksum_for(text: &str, name: &str) -> Result<String> {
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(file)) = (parts.next(), parts.next()) else {
            continue;
        };
        if file.trim_start_matches('*') != name {
            continue;
        }
        let hash = hash.to_ascii_lowercase();
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            bail!("The checksum for {name} is not valid, so the download cannot be verified.");
        }
        return Ok(hash);
    }
    bail!("The checksum file has no entry for {name}, so the download cannot be verified.")
}

/// A name inside a bundle is a plain file name. Anything with a directory or
/// `..` in it is never read, so a bundle cannot reach outside the folder it
/// is unpacked into.
fn plain_file_name(path: &Path) -> Option<String> {
    let mut parts = path.components();
    match (parts.next(), parts.next()) {
        (Some(Component::Normal(name)), None) => name.to_str().map(str::to_owned),
        _ => None,
    }
}

/// The names of the files inside a bundle.
pub fn bundle_entries(bundle: &Path) -> Result<Vec<String>> {
    let file = File::open(bundle).with_context(|| format!("Failed to open {}", bundle.display()))?;
    let mut archive = Archive::new(GzDecoder::new(file));
    let mut names = Vec::new();
    for entry in archive.entries().context("The bundle is not a readable archive")? {
        let entry = entry.context("Failed to read the bundle")?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry.path().context("The bundle has an entry with an invalid name")?;
        if let Some(name) = plain_file_name(&path) {
            names.push(name);
        }
    }
    Ok(names)
}

/// Writes the file called `name` inside a bundle to `dest`. Only that file is
/// unpacked, and only to the path given.
pub fn extract_entry(bundle: &Path, name: &str, dest: &Path) -> Result<()> {
    let file = File::open(bundle).with_context(|| format!("Failed to open {}", bundle.display()))?;
    let mut archive = Archive::new(GzDecoder::new(file));
    for entry in archive.entries().context("The bundle is not a readable archive")? {
        let mut entry = entry.context("Failed to read the bundle")?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry.path().context("The bundle has an entry with an invalid name")?;
        if plain_file_name(&path).as_deref() != Some(name) {
            continue;
        }
        drop(path);
        let mut out = File::create(dest)
            .with_context(|| format!("Failed to create {}", dest.display()))?;
        std::io::copy(&mut entry, &mut out)
            .with_context(|| format!("Failed to unpack {name}"))?;
        return Ok(());
    }
    bail!("{name} is not in the bundle")
}

pub fn sha256_of(path: &Path) -> Result<String> {
    let mut file = File::open(path)
        .with_context(|| format!("Failed to open {}", path.display()))?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub fn verify_sha256(path: &Path, expected: &str, label: &str) -> Result<()> {
    let actual = sha256_of(path)?;
    if actual != expected {
        return Err(anyhow::Error::new(Retryable(format!(
            "Checksum mismatch for {label} (expected {expected}, got {actual})"
        ))));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_release_tags() {
        assert!(check_tag("v0.2.0").is_ok());
        assert!(check_tag("v0.2.0-rc.1").is_ok());
    }

    #[test]
    fn rejects_anything_that_could_change_the_url() {
        for bad in ["", "v1/../x", "v1?x=1", "v1 2", "v1#x", "a%2fb"] {
            assert!(check_tag(bad).is_err(), "'{bad}' should be rejected");
        }
    }

    #[test]
    fn finds_a_file_in_a_sha256sum_file() {
        let text = format!(
            "{}  box-linux-x86_64.tar.gz\n{}  box-macos-aarch64.tar.gz\n",
            "a".repeat(64),
            "B".repeat(64)
        );
        assert_eq!(checksum_for(&text, "box-linux-x86_64.tar.gz").unwrap(), "a".repeat(64));
        assert_eq!(checksum_for(&text, "box-macos-aarch64.tar.gz").unwrap(), "b".repeat(64));
    }

    #[test]
    fn accepts_the_binary_marker_in_a_checksum_line() {
        let text = format!("{} *box-windows-x86_64.tar.gz\n", "c".repeat(64));
        assert_eq!(checksum_for(&text, "box-windows-x86_64.tar.gz").unwrap(), "c".repeat(64));
    }

    #[test]
    fn a_file_without_an_entry_cannot_be_verified() {
        let text = format!("{}  box-linux-x86_64.tar.gz\n", "a".repeat(64));
        assert!(checksum_for(&text, "box-macos-aarch64.tar.gz").is_err());
        assert!(checksum_for("", "box-linux-x86_64.tar.gz").is_err());
    }

    #[test]
    fn rejects_a_malformed_checksum() {
        for bad in ["not-a-hash", &"a".repeat(63), &"g".repeat(64)] {
            let text = format!("{bad}  box-linux-x86_64.tar.gz\n");
            assert!(checksum_for(&text, "box-linux-x86_64.tar.gz").is_err(), "{bad}");
        }
    }

    #[test]
    fn only_plain_file_names_count() {
        assert_eq!(plain_file_name(Path::new("box_1_R4.5_linux-x86_64.tar.gz")).as_deref(), Some("box_1_R4.5_linux-x86_64.tar.gz"));
        for bad in ["dir/file", "../file", "/file", "./a/b", ""] {
            assert_eq!(plain_file_name(Path::new(bad)), None, "{bad}");
        }
    }

    #[test]
    fn hashes_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hello.txt");
        std::fs::write(&path, "hello").unwrap();
        assert_eq!(
            sha256_of(&path).unwrap(),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }

    #[test]
    fn a_mismatch_is_retryable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hello.txt");
        std::fs::write(&path, "hello").unwrap();
        let error = verify_sha256(&path, &"0".repeat(64), "hello.txt").unwrap_err();
        assert!(error.downcast_ref::<Retryable>().is_some());
        assert!(verify_sha256(
            &path,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
            "hello.txt"
        )
        .is_ok());
    }
}
