use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use baler_core::baler_toml::BalerToml;
use baler_core::ops::scan::{add_dependencies, find_missing};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("baler-scan-test-{n}-{}", std::process::id()));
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

const HEADER: &str = "[project]\nname = \"rmod\"\nversion = \"0.1.0\"\ndescription = \"d\"\n\
    authors = [{ name = \"n\", email = \"n@example.com\" }]\nlicense = \"MIT\"\n\
    r_version = \">=4.0.0\"\n";

/// A project whose module `rmod` has `__init__.r` and the given files.
fn project(manifest_tail: &str, files: &[(&str, &str)]) -> Scratch {
    let root = Scratch::new();
    std::fs::write(root.path().join("baler.toml"), format!("{HEADER}{manifest_tail}")).unwrap();
    std::fs::create_dir_all(root.path().join("rmod")).unwrap();
    std::fs::write(root.path().join("rmod/__init__.r"), "").unwrap();
    for (name, text) in files {
        let path = root.path().join("rmod").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

fn missing_names(root: &Scratch) -> Vec<String> {
    find_missing(root.path()).unwrap().missing.into_iter().map(|missing| missing.name).collect()
}

#[test]
fn a_package_used_but_not_declared_is_reported_with_its_first_use() {
    let root = project(
        "",
        &[
            ("a.r", "box::use(dplyr)\nx = cli::cli_abort('x')\n"),
            ("b.r", "cli::cli_inform('y')\n"),
        ],
    );

    let missing = find_missing(root.path()).unwrap().missing;

    let found: Vec<_> = missing.iter().map(|m| (m.name.as_str(), m.file.clone(), m.line)).collect();
    let file = Path::new("rmod").join("a.r");
    assert_eq!(found, [("cli", file.clone(), 2), ("dplyr", file, 1)]);
}

#[test]
fn declared_base_and_module_packages_are_not_reported() {
    let root = project(
        "\n[dependencies]\ndplyr = \"*\"\n\n[dependencies.baler]\nhelpers = { git = \"gh:owner/helpers\" }\n",
        &[(
            "a.r",
            "box::use(dplyr, helpers, stats[sd], Matrix)\nutils::head(x)\nrmod::own()\n",
        )],
    );

    assert!(missing_names(&root).is_empty());
}

#[test]
fn a_package_only_in_extras_is_still_reported() {
    let root = project("\n[extras]\ntestthat = \"*\"\n", &[("a.r", "testthat::expect_true(x)\n")]);

    assert_eq!(missing_names(&root), ["testthat"]);
}

#[test]
fn hidden_folders_and_other_files_are_not_scanned() {
    let root = project(
        "",
        &[(".cache/old.r", "dplyr::filter(x)\n"), ("notes.md", "tidyr::pivot_longer(x)\n")],
    );

    assert!(missing_names(&root).is_empty());
}

#[test]
fn adding_keeps_the_file_and_quotes_names_with_dots() {
    let root = project("\n# runtime\n[dependencies]\ncli = \">=3.6.3\"\n", &[]);

    add_dependencies(root.path(), &["dplyr".to_owned(), "data.table".to_owned()]).unwrap();

    let text = std::fs::read_to_string(root.path().join("baler.toml")).unwrap();
    assert!(text.contains("# runtime\n[dependencies]\ncli = \">=3.6.3\"\n"), "{text}");
    assert!(text.contains("dplyr = \"*\""), "{text}");
    assert!(text.contains("\"data.table\" = \"*\""), "{text}");
    let manifest = BalerToml::from_dir(root.path()).unwrap();
    assert!(manifest.dependencies.packages.contains_key("data.table"));
}

#[test]
fn adding_creates_the_table_next_to_a_module_table() {
    let root = project(
        "\n[dependencies.baler]\nhelpers = { git = \"gh:owner/helpers\" }\n",
        &[("a.r", "box::use(dplyr)\n")],
    );

    add_dependencies(root.path(), &["dplyr".to_owned()]).unwrap();

    let manifest = BalerToml::from_dir(root.path()).unwrap();
    assert!(manifest.dependencies.packages.contains_key("dplyr"));
    assert!(manifest.dependencies.baler.unwrap().contains_key("helpers"));
    assert!(missing_names(&root).is_empty());
}

#[test]
fn adding_never_changes_a_package_that_is_already_declared() {
    let root = project("\n[dependencies]\ncli = \">=3.6.3\"\n", &[]);

    add_dependencies(root.path(), &["cli".to_owned()]).unwrap();

    let text = std::fs::read_to_string(root.path().join("baler.toml")).unwrap();
    assert!(text.contains("cli = \">=3.6.3\""), "{text}");
    assert!(!text.contains("cli = \"*\""), "{text}");
}
