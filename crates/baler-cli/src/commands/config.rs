use anyhow::Result;
use baler_core::settings::{self, SettingsLayer, Source};
use baler_core::user_env::{self, Synced};
use std::path::Path;

pub struct ConfigArgs {
    pub key: Option<String>,
    pub value: Option<String>,
    pub unset: bool,
    pub show_origin: bool,
    pub no_env: bool,
}

pub fn run(args: ConfigArgs) -> Result<()> {
    match (args.key, args.value) {
        (None, _) => list(args.show_origin),
        (Some(key), Some(value)) => set(&key, &value, args.no_env),
        (Some(key), None) if args.unset => unset(&key, args.no_env),
        (Some(key), None) => get(&key),
    }
}

fn get(key: &str) -> Result<()> {
    let current = settings::current()?;
    let (value, _) = current.get(key)?;
    println!("{value}");
    Ok(())
}

fn list(show_origin: bool) -> Result<()> {
    let current = settings::current()?;
    for key in settings::KEYS {
        let (value, source) = current.get(key)?;
        if show_origin {
            println!("{key} = {value}  ({source})");
        } else {
            println!("{key} = {value}");
        }
    }
    Ok(())
}

fn set(key: &str, value: &str, no_env: bool) -> Result<()> {
    let path = settings::user_config_path()?;
    settings::set_in_file(&path, key, value)?;
    println!("Wrote {key} to {}", path.display());
    if key == "lib" && !no_env {
        // Store what the file now holds, so `~` and the like are expanded
        // the same way `{box}` will see them.
        let lib = settings::layer_from_file(&path)?.lib;
        report_env(user_env::sync_lib(lib.as_deref())?);
    }
    warn_if_overridden(key, &path)
}

fn unset(key: &str, no_env: bool) -> Result<()> {
    let path = settings::user_config_path()?;
    if settings::unset_in_file(&path, key)? {
        println!("Removed {key} from {}", path.display());
    } else {
        println!("{key} is not set in {}", path.display());
    }
    if key == "lib" && !no_env {
        report_env(user_env::sync_lib(None)?);
    }
    warn_if_overridden(key, &path)
}

fn report_env(synced: Synced) {
    match synced {
        Synced::WindowsUser => println!(
            "Set BALER_LIB in your user environment, which {{box}} reads. Restart R and your IDE to use it."
        ),
        Synced::Renviron(path) => println!(
            "Set BALER_LIB in {}, which {{box}} reads. Restart R to use it.",
            path.display()
        ),
        Synced::Nothing => {}
    }
}

/// An environment variable beats the file, so say so when what was just
/// written is not the value that applies.
fn warn_if_overridden(key: &str, path: &Path) -> Result<()> {
    let after = settings::load(SettingsLayer::default())?;
    let (value, source) = after.get(key)?;
    if matches!(source, Source::Env(_)) {
        eprintln!(
            "warning: {key} is still {value}, from {source}, which takes precedence over {}",
            path.display()
        );
    }
    Ok(())
}
