//! The `.Renviron` block that carries `BALER_LIB` to R.
//!
//! These go through temp files, never the real home directory.

use std::path::{Path, PathBuf};

fn renviron_in(label: &str) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("baler-renviron-{label}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(".Renviron")
}

#[test]
fn renviron_gets_a_marked_block_and_keeps_what_was_there() {
    let path = renviron_in("add");
    std::fs::write(&path, "A=1").unwrap();
    baler_core::user_env::set_renviron_lib(&path, Some(Path::new("/mods"))).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("A=1\n"));
    assert!(text.contains("BALER_LIB=\"/mods\"\n"));
}

#[test]
fn renviron_block_is_replaced_not_repeated() {
    let path = renviron_in("replace");
    baler_core::user_env::set_renviron_lib(&path, Some(Path::new("/one"))).unwrap();
    baler_core::user_env::set_renviron_lib(&path, Some(Path::new("/two"))).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(text.matches("BALER_LIB=").count(), 1);
    assert!(text.contains("/two"));
}

#[test]
fn renviron_block_is_removed_and_nothing_else() {
    let path = renviron_in("remove");
    std::fs::write(&path, "A=1\nB=2\n").unwrap();
    baler_core::user_env::set_renviron_lib(&path, Some(Path::new("/mods"))).unwrap();
    baler_core::user_env::set_renviron_lib(&path, None).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "A=1\nB=2\n");
}

#[test]
fn removing_from_a_missing_renviron_creates_nothing() {
    let path = renviron_in("missing");
    baler_core::user_env::set_renviron_lib(&path, None).unwrap();
    assert!(!path.exists());
}

#[test]
fn a_block_without_its_closing_line_is_an_error_and_left_alone() {
    let path = renviron_in("broken");
    let broken = "A=1\n# >>> baler (managed by `baler config lib`) >>>\nBALER_LIB=\"/x\"\n";
    std::fs::write(&path, broken).unwrap();
    assert!(baler_core::user_env::set_renviron_lib(&path, Some(Path::new("/y"))).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
}

#[test]
fn a_windows_path_is_written_with_forward_slashes() {
    let path = renviron_in("windows");
    baler_core::user_env::set_renviron_lib(&path, Some(Path::new("C:\\Users\\me\\mods"))).unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains("BALER_LIB=\"C:/Users/me/mods\""));
}
