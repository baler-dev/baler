use baler_core::baler_toml::{ModuleDep, ModuleDepSpec, ModuleSource};
use baler_core::repo::{has_prefix, normalize, Host, Repo};

#[test]
fn a_github_short_form_names_a_github_repository() {
    let repo = Repo::parse("gh:user/repo").unwrap();
    assert_eq!(repo.host, Host::GitHub);
    assert_eq!(repo.path, "user/repo");
    assert_eq!(repo.url(), "https://github.com/user/repo");
}

#[test]
fn a_gitlab_short_form_keeps_its_subgroups() {
    let repo = Repo::parse("gl:group/sub/project").unwrap();
    assert_eq!(repo.host, Host::GitLab);
    assert_eq!(repo.path, "group/sub/project");
    assert_eq!(repo.url(), "https://gitlab.com/group/sub/project");
}

#[test]
fn urls_and_short_forms_name_the_same_repository() {
    let short = Repo::parse("gh:user/repo").unwrap();
    for url in [
        "https://github.com/user/repo",
        "http://github.com/user/repo",
        "https://github.com/user/repo/",
        "https://github.com/user/repo.git",
    ] {
        assert_eq!(Repo::parse(url).unwrap(), short, "{url}");
    }
    assert_eq!(
        Repo::parse("https://gitlab.com/group/project.git").unwrap(),
        Repo::parse("gl:group/project").unwrap()
    );
}

#[test]
fn a_github_path_has_exactly_an_owner_and_a_repo() {
    for spec in ["gh:user", "gh:user/repo/extra", "gh:/repo", "gh:user/", "gh:", "https://github.com/user/repo/tree/main"] {
        assert!(Repo::parse(spec).is_err(), "{spec}");
    }
}

#[test]
fn a_gitlab_path_has_a_group_and_a_project() {
    for spec in ["gl:project", "gl:group//project", "gl:group/ project", "gl:"] {
        assert!(Repo::parse(spec).is_err(), "{spec}");
    }
}

#[test]
fn another_host_is_refused_with_the_forms_that_work() {
    let message = Repo::parse("https://example.com/user/repo").unwrap_err().to_string();
    assert!(message.contains("gh:owner/repo"), "{message}");
    assert!(message.contains("gl:group/project"), "{message}");
}

#[test]
fn normalize_only_rewrites_the_short_forms() {
    assert_eq!(normalize("gh:user/repo").unwrap(), "https://github.com/user/repo");
    assert_eq!(normalize("gl:group/project").unwrap(), "https://gitlab.com/group/project");
    assert_eq!(normalize("https://github.com/user/repo").unwrap(), "https://github.com/user/repo");
    assert_eq!(normalize("https://example.com/x").unwrap(), "https://example.com/x");
    assert!(normalize("gh:nonsense").is_err());
}

#[test]
fn only_the_two_prefixes_count() {
    assert!(has_prefix("gh:user/repo"));
    assert!(has_prefix("gl:group/project"));
    assert!(!has_prefix("gx:user/repo"));
    assert!(!has_prefix("github.com/user/repo"));
    assert!(!has_prefix("mymodule"));
}

fn dep(git: &str) -> ModuleDep {
    ModuleDep::Extended(ModuleDepSpec { git: Some(git.to_owned()), tag: Some("v1".into()), ..Default::default() })
}

#[test]
fn a_short_form_in_baler_toml_becomes_the_url() {
    let source = dep("gh:user/repo").source().unwrap().unwrap();
    assert_eq!(
        source,
        ModuleSource::Git { url: "https://github.com/user/repo".into(), git_ref: Some("v1".into()), module_dir: None }
    );
}

#[test]
fn a_bad_short_form_in_baler_toml_is_an_error() {
    assert!(dep("gh:nonsense").source().is_err());
}
