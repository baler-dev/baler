use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use baler_resolver::usage::packages_in;
use walkdir::WalkDir;

use crate::baler_toml::BalerToml;
use crate::cran::packages::is_base_package;

/// A package the source uses but `[dependencies]` does not list, with the
/// first place it is used. `file` is relative to the project root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingPackage {
    pub name: String,
    pub file: PathBuf,
    pub line: usize,
}

#[derive(Debug)]
pub struct ScanReport {
    pub src_dir: PathBuf,
    pub missing: Vec<MissingPackage>,
}

/// Scans the module's source directory and reports the packages it uses
/// that `[dependencies]` does not list, sorted by name.
///
/// Packages that ship with R, the module itself and the modules under
/// `[dependencies.baler]` are never reported. `[extras]` does not count as
/// a declaration, since extras are not loaded at runtime.
pub fn find_missing(project_root: &Path) -> Result<ScanReport> {
    let manifest = BalerToml::from_dir(project_root)?;
    let src_dir = manifest.resolve_src_dir(project_root)?;

    let modules = manifest.dependencies.baler.iter().flat_map(|modules| modules.keys());
    let declared: BTreeSet<&str> = manifest
        .dependencies
        .packages
        .keys()
        .chain(modules)
        .map(String::as_str)
        .collect();

    let mut first_use: BTreeMap<String, (PathBuf, usize)> = BTreeMap::new();
    let walker = WalkDir::new(&src_dir)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| {
            entry.depth() == 0 || !entry.file_name().to_string_lossy().starts_with('.')
        });
    for entry in walker {
        let entry = entry.with_context(|| format!("Failed to read {}", src_dir.display()))?;
        if !entry.file_type().is_file() || !is_r_file(entry.path()) {
            continue;
        }
        let bytes = std::fs::read(entry.path())
            .with_context(|| format!("Failed to read {}", entry.path().display()))?;
        let text = String::from_utf8_lossy(&bytes);
        for used in packages_in(&text) {
            let known = declared.contains(used.package.as_str())
                || is_base_package(&used.package)
                || used.package == manifest.project.name;
            if known {
                continue;
            }
            let file = entry.path().strip_prefix(project_root).unwrap_or(entry.path());
            first_use
                .entry(used.package)
                .or_insert_with(|| (file.to_path_buf(), used.line));
        }
    }

    let missing = first_use
        .into_iter()
        .map(|(name, (file, line))| MissingPackage { name, file, line })
        .collect();
    Ok(ScanReport { src_dir, missing })
}

/// Adds each name to `[dependencies]` in `baler.toml` as `"*"`, keeping the
/// rest of the file as it is. A name that is already a key is left alone.
pub fn add_dependencies(project_root: &Path, names: &[String]) -> Result<()> {
    let path = project_root.join("baler.toml");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    let mut document = text
        .parse::<toml_edit::DocumentMut>()
        .with_context(|| format!("Failed to parse {}", path.display()))?;

    let dependencies = document
        .as_table_mut()
        .entry("dependencies")
        .or_insert_with(toml_edit::table)
        .as_table_mut()
        .with_context(|| {
            format!(
                "`dependencies` in {} is not a table. Write it as `[dependencies]` so packages can be added.",
                path.display()
            )
        })?;
    dependencies.set_implicit(false);
    for name in names {
        if !dependencies.contains_key(name) {
            dependencies.insert(name, toml_edit::value("*"));
        }
    }

    std::fs::write(&path, document.to_string())
        .with_context(|| format!("Failed to write {}", path.display()))
}

fn is_r_file(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("r"))
}
