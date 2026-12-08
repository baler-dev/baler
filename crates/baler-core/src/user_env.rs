//! Makes the modules folder visible to `{box}`, which reads `BALER_LIB`.
//!
//! A program cannot change the environment of the shell or R session that
//! started it, so the value is stored where new processes pick it up: the
//! user environment on Windows, a marked block in `.Renviron` elsewhere.

use crate::settings::write_atomic;
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

const NAME: &str = "BALER_LIB";
const RENVIRON_BEGIN: &str = "# >>> baler (managed by `baler config lib`) >>>";
const RENVIRON_END: &str = "# <<< baler <<<";

/// `setx` refuses values longer than this.
const SETX_LIMIT: usize = 1024;

/// Where `BALER_LIB` was stored, or removed from.
#[derive(Debug, PartialEq, Eq)]
pub enum Synced {
    /// The Windows user environment, read by every new process.
    WindowsUser,
    /// The `.Renviron` R reads at startup.
    Renviron(PathBuf),
    /// There was nothing to remove.
    Nothing,
}

/// Stores `modules`, the folder `{box}` searches, as `BALER_LIB`, or removes
/// it when `modules` is `None`.
pub fn sync_lib(lib: Option<&Path>) -> Result<Synced> {
    if cfg!(windows) {
        set_windows_user_var(lib)
    } else {
        let path = renviron_path()?;
        let existed = path.exists();
        set_renviron_lib(&path, lib)?;
        if lib.is_none() && !existed {
            return Ok(Synced::Nothing);
        }
        Ok(Synced::Renviron(path))
    }
}

/// R reads values as they are, so a Windows path uses `/`.
fn as_env_value(lib: &Path) -> Result<String> {
    Ok(lib.to_str().context("The path is not valid text")?.replace('\\', "/"))
}

fn set_windows_user_var(lib: Option<&Path>) -> Result<Synced> {
    use std::process::Command;
    match lib {
        Some(lib) => {
            let value = as_env_value(lib)?;
            if value.len() > SETX_LIMIT {
                bail!("The path is longer than the {SETX_LIMIT} characters Windows allows in a variable");
            }
            let out = Command::new("setx").arg(NAME).arg(&value).output().context("Could not run setx")?;
            if !out.status.success() {
                bail!("setx failed: {}", String::from_utf8_lossy(&out.stderr).trim());
            }
            Ok(Synced::WindowsUser)
        }
        None => {
            // `setx` cannot delete a variable, but it does tell running
            // programs the environment changed. Blank it first so they
            // notice, then remove the entry. A missing entry is fine.
            let _ = Command::new("setx").arg(NAME).arg("").output();
            let out = Command::new("reg")
                .args(["delete", "HKCU\\Environment", "/v", NAME, "/f"])
                .output()
                .context("Could not run reg")?;
            Ok(if out.status.success() { Synced::WindowsUser } else { Synced::Nothing })
        }
    }
}

/// The `.Renviron` R reads at startup: `R_ENVIRON_USER` when it is set,
/// otherwise `.Renviron` in the home directory.
pub fn renviron_path() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("R_ENVIRON_USER").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(path));
    }
    Ok(crate::paths::home_dir()?.join(".Renviron"))
}

/// Makes the `.Renviron` at `path` set `BALER_LIB` to `lib`, or stop
/// setting it when `lib` is `None`. Only the block baler wrote, between
/// two marker comments, is ever changed.
pub fn set_renviron_lib(path: &Path, lib: Option<&Path>) -> Result<()> {
    let existing = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e).with_context(|| format!("Could not read {}", path.display())),
    };
    let stripped = strip_block(&existing).with_context(|| format!("Invalid {}", path.display()))?;
    let mut text = match (&stripped, lib) {
        (None, None) => return Ok(()),
        (Some(rest), _) => rest.clone(),
        (None, Some(_)) => existing,
    };
    if let Some(lib) = lib {
        let lib = as_env_value(lib)?;
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("{RENVIRON_BEGIN}\n{NAME}=\"{lib}\"\n{RENVIRON_END}\n"));
    }
    write_atomic(path, &text)
}

/// `text` without baler's block, or `None` when it has no such block.
fn strip_block(text: &str) -> Result<Option<String>> {
    let lines: Vec<&str> = text.lines().collect();
    let Some(start) = lines.iter().position(|line| line.trim() == RENVIRON_BEGIN) else {
        return Ok(None);
    };
    let end = lines[start..]
        .iter()
        .position(|line| line.trim() == RENVIRON_END)
        .map(|offset| start + offset)
        .context("The baler block has no closing line. Remove it by hand")?;
    let mut kept = lines[..start].to_vec();
    kept.extend(&lines[end + 1..]);
    let mut out = kept.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    Ok(Some(out))
}
