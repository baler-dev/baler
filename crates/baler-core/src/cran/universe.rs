//! The CRAN side of the solver's `Universe`: every repository a project
//! uses, each looked up lazily, plus each repository's Archive/ for older
//! releases.
//!
//! Which repository a package comes from is decided in one place, so the
//! same package never resolves differently depending on who asked for it:
//!
//! 1. A package the project declares directly comes from the repository it
//!    declares, always.
//! 2. Any other package (a transitive dependency) is searched for in the
//!    default CRAN first, then in the declared repositories in alphabetical
//!    order, and comes from the first one that has it. A private repository
//!    therefore cannot take over a CRAN package name for a dependency nobody
//!    declared. To use the private copy, declare it with `repo`.
//! 3. A dependency found in none of them is assumed to be installed already
//!    (a Bioconductor package, say), with a warning, as it always has been.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use anyhow::{bail, Context, Result};

use crate::baler_toml::DEFAULT_CRAN_MIRROR;
use crate::cran::client::git;
use crate::cran::packages::{
    fetch, fetch_archive_deps, fetch_archive_versions, PackageRecord, RVersion,
};
use crate::resolver::{Node, Universe};
use crate::ver::{Ver, VerReq};

pub type Index = HashMap<String, PackageRecord>;

/// Everything that needs the network, so tests can run without one.
pub struct Sources<'a> {
    /// The package index of a repository.
    pub index: &'a dyn Fn(&str) -> Result<Index>,
    /// The archived releases of a package: `(repo, package)`.
    pub archive_versions: &'a dyn Fn(&str, &str) -> Result<Vec<RVersion>>,
    /// The dependencies of one archived release: `(repo, package, release)`.
    pub archive_deps: &'a dyn Fn(&str, &str, &RVersion) -> Result<Vec<(String, String)>>,
}

/// The index of a CRAN-like repository, or the one package of a GitHub source.
fn fetch_index(repo: &str) -> Result<Index> {
    if git::is_git_id(repo) {
        println!("Reading DESCRIPTION from {repo}...");
        git::fetch_index(repo)
    } else {
        println!("Fetching package index from {repo}...");
        fetch(repo)
    }
}

fn list_archive(repo: &str, name: &str) -> Result<Vec<RVersion>> {
    println!(" [checking] {name}: searching the archive of {repo}...");
    fetch_archive_versions(repo, name)
}

impl Sources<'static> {
    pub fn network() -> Self {
        Self {
            index: &fetch_index,
            archive_versions: &list_archive,
            archive_deps: &fetch_archive_deps,
        }
    }
}

/// Keeps every index and archive listing that `inner` fetched, so a command
/// that resolves several groups (`baler lock` does runtime, build and extras)
/// downloads each one once instead of once per group. Lives for one command.
pub struct Remembered<'a> {
    inner: &'a Sources<'a>,
    indexes: RefCell<HashMap<String, Index>>,
    listings: RefCell<HashMap<(String, String), Vec<RVersion>>>,
}

impl<'a> Remembered<'a> {
    pub fn new(inner: &'a Sources<'a>) -> Self {
        Self { inner, indexes: RefCell::default(), listings: RefCell::default() }
    }

    pub fn index(&self, repo: &str) -> Result<Index> {
        if let Some(known) = self.indexes.borrow().get(repo) {
            return Ok(known.clone());
        }
        let fetched = (self.inner.index)(repo)?;
        self.indexes.borrow_mut().insert(repo.to_owned(), fetched.clone());
        Ok(fetched)
    }

    pub fn archive_versions(&self, repo: &str, name: &str) -> Result<Vec<RVersion>> {
        let key = (repo.to_owned(), name.to_owned());
        if let Some(known) = self.listings.borrow().get(&key) {
            return Ok(known.clone());
        }
        let listed = (self.inner.archive_versions)(repo, name)?;
        self.listings.borrow_mut().insert(key, listed.clone());
        Ok(listed)
    }
}

pub struct CranUniverse<'a> {
    sources: &'a Sources<'a>,
    declared: HashMap<String, String>,
    search: Vec<String>,
    leaves: HashSet<String>,
    indexes: RefCell<HashMap<String, Rc<Index>>>,
    located: RefCell<HashMap<String, Option<String>>>,
    archived: RefCell<HashMap<(String, String), Vec<RVersion>>>,
    warned: RefCell<HashSet<String>>,
}

fn same_repo(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}

impl<'a> CranUniverse<'a> {
    /// `declared` maps each directly requested package to its repository.
    /// `leaves` are packages fixed by a lock: the solver is told they have no
    /// dependencies, because the lock already lists everything they need.
    pub fn new(
        sources: &'a Sources<'a>,
        declared: HashMap<String, String>,
        leaves: HashSet<String>,
    ) -> Self {
        // A GitHub source holds the one package it was declared for, so it is
        // never searched for somebody else's dependency.
        let mut others: Vec<String> = declared
            .values()
            .filter(|repo| !git::is_git_id(repo))
            .cloned()
            .collect();
        others.sort();
        let mut search = vec![DEFAULT_CRAN_MIRROR.to_owned()];
        for repo in others {
            if !search.iter().any(|known| same_repo(known, &repo)) {
                search.push(repo);
            }
        }
        Self {
            sources,
            declared,
            search,
            leaves,
            indexes: RefCell::default(),
            located: RefCell::default(),
            archived: RefCell::default(),
            warned: RefCell::default(),
        }
    }

    fn index_of(&self, repo: &str) -> Result<Rc<Index>> {
        if let Some(known) = self.indexes.borrow().get(repo) {
            return Ok(known.clone());
        }
        let fetched = Rc::new((self.sources.index)(repo)?);
        self.indexes.borrow_mut().insert(repo.to_owned(), fetched.clone());
        Ok(fetched)
    }

    /// The repository `name` comes from, or `None` when no repository has it.
    pub fn repo_of(&self, name: &str) -> Result<Option<String>> {
        if let Some(known) = self.located.borrow().get(name) {
            return Ok(known.clone());
        }
        let repo = match self.declared.get(name) {
            Some(declared) => Some(declared.clone()),
            None => {
                let mut found = None;
                for repo in &self.search {
                    if self.index_of(repo)?.contains_key(name) {
                        found = Some(repo.clone());
                        break;
                    }
                }
                found
            }
        };
        self.located.borrow_mut().insert(name.to_owned(), repo.clone());
        Ok(repo)
    }

    fn archived_releases(&self, repo: &str, name: &str) -> Result<Vec<RVersion>> {
        // A GitHub source has one release, the commit it names.
        if git::is_git_id(repo) {
            return Ok(Vec::new());
        }
        let key = (repo.to_owned(), name.to_owned());
        if let Some(known) = self.archived.borrow().get(&key) {
            return Ok(known.clone());
        }
        let listed = (self.sources.archive_versions)(repo, name)
            .with_context(|| format!("Failed to list the archived releases of '{name}'"))?;
        self.archived.borrow_mut().insert(key, listed.clone());
        Ok(listed)
    }

    /// Holds these packages where the lock put them: the solver is told they
    /// have no dependencies, as with `leaves` in `new`.
    pub fn set_leaves(&mut self, leaves: HashSet<String>) {
        self.leaves = leaves;
    }

    /// The published version a lock pin stands for. The lock stores `semver`,
    /// which pads `1.0` to `1.0.0`, and R treats those as two versions. A
    /// release spelled exactly like the pin wins over one that only matches
    /// after padding. A pin that matches no release is returned unchanged.
    pub fn published(&self, name: &str, pin: &Ver) -> Result<Ver> {
        // Only an `x.y.0` pin can stand for a two-part release.
        if !matches!(pin.parts(), [_, _, 0]) {
            return Ok(pin.clone());
        }
        let Some(repo) = self.repo_of(name)? else {
            return Ok(pin.clone());
        };
        let padded = pin.to_semver();
        let index = self.index_of(&repo)?;
        let current = index.get(name).map(|record| record.version.ver());
        if let Some(current) = current.filter(|ver| ver.to_semver() == padded) {
            return Ok(current.clone());
        }
        let archived = self.archived_releases(&repo, name)?;
        let found = archived
            .iter()
            .find(|release| release.ver() == pin)
            .or_else(|| archived.iter().find(|release| release.ver().to_semver() == padded));
        Ok(found.map_or_else(|| pin.clone(), |release| release.ver().clone()))
    }

    /// The release of `name` with this version, spelled the way the
    /// repository publishes it (`0.3-1`, not `0.3.1`), and the repository it
    /// comes from. This is what turns a version read from a lock, which may
    /// have lost its original spelling, back into something that can be
    /// downloaded.
    pub fn release(&self, name: &str, version: &Ver) -> Result<(RVersion, String)> {
        let Some(repo) = self.repo_of(name)? else {
            bail!("'{name}' is not in any package index");
        };
        if let Some(record) = self.index_of(&repo)?.get(name) {
            if record.version.ver() == version {
                let source = record.source.clone().unwrap_or(repo);
                return Ok((record.version.clone(), source));
            }
        }
        match self
            .archived_releases(&repo, name)?
            .into_iter()
            .find(|release| release.ver() == version)
        {
            Some(release) => Ok((release, repo)),
            None => bail!("{name} {version} is neither current nor in the archive of {repo}"),
        }
    }

    /// Names the newest release of `name` depends on, as the index lists them.
    pub fn index_dependency_names(&self, name: &str) -> Result<Vec<String>> {
        let Some(repo) = self.repo_of(name)? else {
            return Ok(Vec::new());
        };
        Ok(self
            .index_of(&repo)?
            .get(name)
            .map(|record| record.deps.iter().map(|(dep, _)| dep.clone()).collect())
            .unwrap_or_default())
    }

    fn warn_unavailable(&self, package: &str, dependency: &str) {
        if self.warned.borrow_mut().insert(dependency.to_owned()) {
            eprintln!(
                "  [warn] '{dependency}' (needed by {package}) is in no package index, \
                 assuming it is already installed"
            );
        }
    }
}

fn cran_name(node: &Node) -> Result<&str> {
    match node {
        Node::Cran(name) => Ok(name),
        other => bail!("{other} is not a CRAN package"),
    }
}

impl Universe for CranUniverse<'_> {
    fn current(&self, node: &Node) -> Result<Option<Ver>> {
        let name = cran_name(node)?;
        let Some(repo) = self.repo_of(name)? else {
            return Ok(None);
        };
        Ok(self.index_of(&repo)?.get(name).map(|record| record.version.ver().clone()))
    }

    fn older(&self, node: &Node) -> Result<Vec<Ver>> {
        let name = cran_name(node)?;
        let Some(repo) = self.repo_of(name)? else {
            return Ok(Vec::new());
        };
        let index = self.index_of(&repo)?;
        let newest = index.get(name).map(|record| record.version.ver());
        Ok(self
            .archived_releases(&repo, name)?
            .iter()
            .map(|release| release.ver().clone())
            .filter(|ver| Some(ver) != newest)
            .collect())
    }

    fn dependencies(&self, node: &Node, version: &Ver) -> Result<Vec<(Node, VerReq)>> {
        let name = cran_name(node)?;
        if self.leaves.contains(name) {
            return Ok(Vec::new());
        }
        let Some(repo) = self.repo_of(name)? else {
            bail!("'{name}' is not in any package index");
        };
        let index = self.index_of(&repo)?;
        let Some(record) = index.get(name) else {
            bail!("'{name}' is not in the package index of {repo}");
        };

        let declared = if record.version.ver() == version {
            record.deps.clone()
        } else {
            let (release, _) = self.release(name, version)?;
            (self.sources.archive_deps)(&repo, name, &release)?
        };

        let mut found = Vec::with_capacity(declared.len());
        for (dependency, constraint) in declared {
            if self.repo_of(&dependency)?.is_none() {
                self.warn_unavailable(name, &dependency);
                continue;
            }
            let req = VerReq::parse(&constraint).with_context(|| {
                format!(
                    "{name} {version} declares the version constraint {constraint:?} for \
                     '{dependency}', which baler cannot read"
                )
            })?;
            found.push((Node::Cran(dependency), req));
        }
        Ok(found)
    }
}
