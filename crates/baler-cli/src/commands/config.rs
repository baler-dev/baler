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
        let synced = user_env::sync_lib(lib.as_deref())?;
        report_env(synced, false);
    }
    // warn_if_overridden(key, &path, key == "lib" && !no_env)
    warn_if_overridden(key, &path, key == "lib" && !no_env && cfg!(windows))
}

fn unset(key: &str, no_env: bool) -> Result<()> {
    let path = settings::user_config_path()?;
    if settings::unset_in_file(&path, key)? {
        println!("Removed {key} from {}", path.display());
    } else {
        println!("{key} is not set in {}", path.display());
    }
    if key == "lib" && !no_env {
        report_env(user_env::sync_lib(None)?, true);
    }
    // warn_if_overridden(key, &path, key == "lib" && !no_env)
    warn_if_overridden(key, &path, key == "lib" && !no_env && cfg!(windows))
}

fn report_env(synced: Synced, removed: bool) {
    match (synced, removed) {
        (Synced::WindowsUser, false) => println!(
            "Set BALER_LIB in your user environment, which {{box}} reads. Restart R session to use it."
        ),
        (Synced::WindowsUser, true) => println!(
            "Removed BALER_LIB from your user environment. Restart R session for it to take effect."
        ),
        (Synced::Renviron(path), false) => println!(
            "Set BALER_LIB in {}, which {{box}} reads. Restart R session to use it.",
            path.display()
        ),
        (Synced::Renviron(path), true) => println!(
            "Removed BALER_LIB from {}. Restart R session for it to take effect.",
            path.display()
        ),
        (Synced::Nothing, _) => {}
    }
}

/// An environment variable beats the file, so say so when what was just
/// written is not the value that applies. `stored_for_new_processes` is
/// true when `lib` was also stored for new processes, which this terminal
/// is not one of.
fn warn_if_overridden(key: &str, path: &Path, stored_for_new_processes: bool) -> Result<()> {
    let after = settings::load(SettingsLayer::default())?;
    let (value, source) = after.get(key)?;
    if !matches!(source, Source::Env(_)) {
        return Ok(());
    }
    if stored_for_new_processes {
        eprintln!(
            "note: this terminal still has {source} set to {value}, so baler keeps using it here. Open a new terminal to pick up the change."
        );
    } else {
        eprintln!(
            "warning: {key} is still {value}, from {source}, which takes precedence over {}",
            path.display()
        );
    }
    Ok(())
}
