use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;

use anyhow::{bail, Context, Result};
use baler_core::ops::scan;

pub struct ScanArgs {
    pub path: String,
    pub write: bool,
}

pub fn run(args: ScanArgs) -> Result<()> {
    let root = Path::new(&args.path);
    let report = scan::find_missing(root)?;
    let src_dir = report.src_dir.strip_prefix(root).unwrap_or(&report.src_dir);
    if report.missing.is_empty() {
        println!("Every package used in {} is listed in baler.toml.", src_dir.display());
        return Ok(());
    }

    println!(
        "Found {} used in {} but not listed under [dependencies] in baler.toml:",
        packages(report.missing.len()),
        src_dir.display()
    );
    for missing in &report.missing {
        println!("  {} ({}:{})", missing.name, missing.file.display(), missing.line);
    }

    let names: Vec<String> = report.missing.iter().map(|missing| missing.name.clone()).collect();
    if !args.write {
        if !std::io::stdin().is_terminal() {
            bail!(
                "Add them to [dependencies] in baler.toml, or run `baler scan --write` to add them as \"*\"."
            );
        }
        if !confirm("Add them to [dependencies] in baler.toml as \"*\"? [y/N] ")? {
            println!("Nothing was written.");
            return Ok(());
        }
    }

    scan::add_dependencies(root, &names)?;
    println!(
        "Added {} to [dependencies] in baler.toml as \"*\". Run `baler lock` to pin them.",
        packages(names.len())
    );
    Ok(())
}

fn packages(count: usize) -> String {
    match count {
        1 => "1 package".to_owned(),
        _ => format!("{count} packages"),
    }
}

fn confirm(question: &str) -> Result<bool> {
    print!("{question}");
    std::io::stdout().flush().context("Failed to show the question")?;
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer).context("Failed to read the answer")?;
    Ok(matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes"))
}
