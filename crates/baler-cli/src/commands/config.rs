use anyhow::{Context, Result, bail};
use baler_core::paths::modules_dir;
use baler_core::settings::{self, SettingsLayer, Source};
use baler_core::user_env::{self, Synced};
use std::path::Path;
use std::process::Command;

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
        (Some(key), None) if key == "edit" => edit(args.no_env),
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
        // the same way `{box}` will see them. `{box}` reads the modules
        // folder, not the root.
        let lib = settings::layer_from_file(&path)?.lib;
        let synced = user_env::sync_lib(lib.as_deref().map(modules_dir).as_deref())?;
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
    if key == "lib" {
        warn_if_modules_overridden(&after, path, stored_for_new_processes);
    }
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

/// `BALER_LIB` names the modules folder directly, so it beats the folder
/// `lib` gives. It is only worth a word when it names another folder.
fn warn_if_modules_overridden(after: &settings::Settings, path: &Path, stored_for_new_processes: bool) {
    let modules = &after.modules;
    if !matches!(modules.source, Source::Env(_)) || modules.value == modules_dir(&after.lib.value) {
        return;
    }
    let (value, source) = (modules.value.display(), &modules.source);
    if stored_for_new_processes {
        eprintln!(
            "note: this terminal still has {source} set to {value}, so baler keeps using it here. Open a new terminal to pick up the change."
        );
    } else {
        eprintln!(
            "warning: modules are still installed in {value}, from {source}, which takes precedence over lib in {}",
            path.display()
        );
    }
}

/// Opens the config file in the user's editor, then checks what was saved.
/// `lib` is stored for `{box}` outside this file, so a change made here
/// has to be carried over the same way `baler config lib` does it.
fn edit(no_env: bool) -> Result<()> {
    let path = settings::user_config_path()?;
    let parent = path.parent().context("The config file has no parent directory")?;
    std::fs::create_dir_all(parent).with_context(|| format!("Could not create {}", parent.display()))?;
    let before = settings::layer_from_file(&path).ok().and_then(|layer| layer.lib);
    open_in_editor(&path)?;
    if !path.exists() {
        return Ok(());
    }
    let after = settings::layer_from_file(&path)
        .with_context(|| format!("{} was saved, but it is not valid", path.display()))?
        .lib;
    if !no_env && before != after {
        let synced = user_env::sync_lib(after.as_deref().map(modules_dir).as_deref())?;
        report_env(synced, after.is_none());
    }
    Ok(())
}

/// The editor to run: `VISUAL`, then `EDITOR`, then one every system has.
fn editor_command(visual: Option<String>, editor: Option<String>) -> String {
    [visual, editor]
        .into_iter()
        .flatten()
        .find(|value| !value.trim().is_empty())
        .unwrap_or_else(|| if cfg!(windows) { "notepad" } else { "vi" }.to_string())
}

fn open_in_editor(path: &Path) -> Result<()> {
    let editor = editor_command(std::env::var("VISUAL").ok(), std::env::var("EDITOR").ok());
    // The editor is run through the shell, so a value like `code -w` works.
    #[cfg(windows)]
    let status = {
        use std::os::windows::process::CommandExt;
        Command::new("cmd").arg("/C").raw_arg(format!("{editor} \"{}\"", path.display())).status()
    };
    #[cfg(not(windows))]
    let status = Command::new("sh").arg("-c").arg(format!("{editor} \"$1\"")).arg("baler").arg(path).status();
    let status = status.with_context(|| format!("Could not run the editor `{editor}`"))?;
    if !status.success() {
        bail!("The editor `{editor}` exited with {status}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::editor_command;

    fn some(text: &str) -> Option<String> {
        Some(text.to_string())
    }

    #[test]
    fn visual_beats_editor() {
        assert_eq!(editor_command(some("code -w"), some("nano")), "code -w");
    }

    #[test]
    fn editor_is_used_without_visual() {
        assert_eq!(editor_command(None, some("nano")), "nano");
    }

    #[test]
    fn an_empty_value_counts_as_unset() {
        assert_eq!(editor_command(some(" "), some("nano")), "nano");
    }

    #[test]
    fn a_default_editor_is_used_when_neither_is_set() {
        assert!(!editor_command(None, None).is_empty());
    }
}
