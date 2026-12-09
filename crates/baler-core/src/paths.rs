use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

const BALER_R_LIB_ENV: &str = "BALER_R_LIB";
const BALER_DIR: &str = ".baler";
const MODULES_DIR: &str = "modules";

/// The home directory. `USERPROFILE` and then `HOME` come first, the same
/// two variables `{box}` uses to find `~/.baler`, so both agree. Only when
/// neither is set is the system asked. On Windows that matters, since the
/// system lookup ignores both variables.
pub(crate) fn home_dir() -> Result<PathBuf> {
    for name in ["USERPROFILE", "HOME"] {
        if let Some(value) = std::env::var_os(name).filter(|value| !value.is_empty()) {
            return Ok(PathBuf::from(value));
        }
    }
    dirs::home_dir().context("Cannot find home directory")
}

/// `~/.baler`, which holds the config file.
pub fn baler_home_dir() -> Result<PathBuf> {
    Ok(home_dir()?.join(BALER_DIR))
}

/// The root `lib` has when no setting names another one: the home
/// directory, so the modules land in `~/.baler/modules`.
pub fn default_lib() -> Result<PathBuf> {
    home_dir()
}

/// `<lib>/.baler/modules`, the folder `{box}` searches for modules.
pub fn modules_dir(lib: &Path) -> PathBuf {
    lib.join(BALER_DIR).join(MODULES_DIR)
}

/// The directory modules are installed into: `BALER_LIB` when it is set,
/// otherwise `.baler/modules` inside `lib`. See [`crate::settings`].
pub fn resolve_install_dir() -> Result<PathBuf> {
    Ok(crate::settings::current()?.modules.value)
}

pub struct RPlatform {
    pub os: RPlatformOs,
    pub r_version_short: String,
    pub arch: String,
}

pub enum RPlatformOs {
    Windows,
    MacOs,
    Linux(Option<String>),
    Other,
}

pub fn detect_r_platform() -> Result<RPlatform> {
    let os = if cfg!(target_os = "windows") {
        RPlatformOs::Windows
    } else if cfg!(target_os = "macos") {
        RPlatformOs::MacOs
    } else if cfg!(target_os = "linux") {
        RPlatformOs::Linux(detect_linux_codename())
    } else {
        RPlatformOs::Other
    };

    // Ask R for both its version and its actual running architecture in one
    // call — R.version$arch reflects what the R process itself was built
    // for, which is what determines which binary it can load. Reading this
    // from R directly, rather than from the arch baler itself was
    // compiled for, stays correct even if baler and R ever end up running
    // under different architectures (e.g. one under Rosetta).
    let output = std::process::Command::new("Rscript")
        .args([
            "-e",
            "cat(paste(R.version$major, strsplit(R.version$minor, '.', fixed=TRUE)[[1]][1], sep='.'), R.version$arch)",
        ])
        .output()
        .context("Failed to run Rscript to detect R version — is R installed and on PATH?")?;

    let stdout = String::from_utf8(output.stdout)
        .context("Rscript output was not valid UTF-8")?;
    let mut fields = stdout.trim().split_whitespace();

    let r_version_short = fields
        .next()
        .filter(|s| !s.is_empty())
        .context("Could not determine R version from Rscript output")?
        .to_owned();

    let arch = fields
        .next()
        .filter(|s| !s.is_empty())
        .context("Could not determine R architecture from Rscript output")?
        .to_owned();

    Ok(RPlatform { os, r_version_short, arch })
}

/// Best-effort Ubuntu/Debian codename detection for Package Manager's
/// `/bin/linux/<distro>-<arch>/<r-version>` binary URLs (see
/// `cran::client::binary_url_for`). Reads `VERSION_CODENAME` from
/// `/etc/os-release`, which Ubuntu and Debian both set. RHEL,
/// openSUSE, and other distros generally don't set it. A `None`
/// return there isn't an error, it just means there's nothing to
/// build a Package Manager URL from, so the caller falls back to
/// source, same as an unrecognized macOS architecture already does.
fn detect_linux_codename() -> Option<String> {
    let content = std::fs::read_to_string("/etc/os-release").ok()?;
    for line in content.lines() {
        if let Some(value) = line.strip_prefix("VERSION_CODENAME=") {
            let trimmed = value.trim().trim_matches('"');
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}

/// Detect the full major.minor.patch version of the R currently on
/// PATH, for comparing against a module's `r_version` constraint.
/// Deliberately separate from `detect_r_platform`'s `r_version_short`,
/// which truncates to major.minor for CRAN binary path construction —
/// a different concern with a different required precision.
pub fn detect_r_version() -> Result<semver::Version> {
    let output = std::process::Command::new("Rscript")
        .args(["-e", "cat(as.character(getRversion()))"])
        .output()
        .context("Failed to run Rscript to detect R version — is R installed and on PATH?")?;

    let stdout = String::from_utf8(output.stdout)
        .context("Rscript output was not valid UTF-8")?;
    let trimmed = stdout.trim();

    semver::Version::parse(trimmed)
        .with_context(|| format!("Could not parse R version from Rscript output: '{trimmed}'"))
}

pub fn resolve_r_lib_dir() -> Result<PathBuf> {
    if let Ok(lib) = std::env::var(BALER_R_LIB_ENV) {
        if !lib.is_empty() {
            return Ok(PathBuf::from(lib));
        }
    }

    if let Ok(lib) = std::env::var("R_LIBS_USER") {
        if !lib.is_empty() {
            return Ok(PathBuf::from(lib));
        }
    }

    // Last resort: ask R directly
    let output = std::process::Command::new("Rscript")
        .args(["-e", "cat(.libPaths()[1])"])
        .output()
        .context("Failed to run Rscript — is R installed and on PATH?")?;

    let path_str = String::from_utf8(output.stdout)
        .context("Rscript output was not valid UTF-8")?;
    let path_str = path_str.trim();

    if path_str.is_empty() {
        anyhow::bail!(
            "Could not determine R library path. \
             Set BALER_R_LIB to the path of your R library."
        );
    }

    Ok(PathBuf::from(path_str))
}
