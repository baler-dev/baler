//! Integration tests for `baler scan`. Each one runs the real `baler`
//! binary on its own scratch project. Standard input is not a terminal
//! here, so nothing is ever asked.

use assert_cmd::Command;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("baler-scan-cli-{label}-{n}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn baler(workdir: &Path) -> Command {
    let mut cmd = Command::cargo_bin("baler").expect("baler binary should be built by `cargo test`");
    let no_home = std::env::temp_dir().join("baler-tests-no-home");
    cmd.current_dir(workdir);
    cmd.env_remove("RUST_BACKTRACE");
    cmd.env("HOME", &no_home);
    cmd.env("USERPROFILE", &no_home);
    cmd.env("BALER_LIB", workdir.join("lib"));
    cmd
}

fn stdout_of(assert: &assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.get_output().stdout.clone()).unwrap()
}

fn stderr_of(assert: &assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.get_output().stderr.clone()).unwrap()
}

/// Scaffolds `rmod` with `baler init` and gives its source file `a.r`.
fn project_using(workdir: &Scratch, code: &str) -> PathBuf {
    baler(workdir.path()).args(["init", "rmod"]).assert().success();
    let project = workdir.path().join("rmod-proj");
    std::fs::write(project.join("rmod").join("a.r"), code).unwrap();
    project
}

#[test]
fn it_reports_the_missing_packages_and_fails_without_write() {
    let workdir = Scratch::new("report");
    let project = project_using(&workdir, "box::use(dplyr)\ncli::cli_abort('x')\n");
    let before = std::fs::read_to_string(project.join("baler.toml")).unwrap();

    let assert = baler(&project).arg("scan").assert().failure();

    let stdout = stdout_of(&assert);
    assert!(stdout.contains("Found 2 packages used in"), "{stdout}");
    assert!(stdout.contains("cli ("), "{stdout}");
    assert!(stdout.contains("a.r:2)"), "{stdout}");
    assert!(stdout.contains("dplyr ("), "{stdout}");
    assert!(stderr_of(&assert).contains("--write"));
    assert_eq!(std::fs::read_to_string(project.join("baler.toml")).unwrap(), before);
}

#[test]
fn write_adds_the_packages_and_a_second_scan_finds_nothing() {
    let workdir = Scratch::new("write");
    let project = project_using(&workdir, "box::use(dplyr)\n");

    let assert = baler(&project).args(["scan", "--write"]).assert().success();

    assert!(stdout_of(&assert).contains("Added 1 package to [dependencies]"));
    assert!(stdout_of(&assert).contains("baler lock"));
    let toml = std::fs::read_to_string(project.join("baler.toml")).unwrap();
    assert!(toml.contains("dplyr = \"*\""), "{toml}");
    let again = baler(&project).arg("scan").assert().success();
    assert!(stdout_of(&again).contains("is listed in baler.toml"));
}

#[test]
fn it_succeeds_quietly_when_nothing_is_missing() {
    let workdir = Scratch::new("clean");
    let project = project_using(&workdir, "box::use(stats[sd])\nutils::head(x)\n");

    let assert = baler(&project).arg("scan").assert().success();

    assert!(stdout_of(&assert).contains("Every package used in"));
}

#[test]
fn it_takes_the_project_path_as_an_argument() {
    let workdir = Scratch::new("path");
    let project = project_using(&workdir, "box::use(dplyr)\n");

    baler(workdir.path()).args(["scan", "rmod-proj", "--write"]).assert().success();

    let toml = std::fs::read_to_string(project.join("baler.toml")).unwrap();
    assert!(toml.contains("dplyr = \"*\""), "{toml}");
}
