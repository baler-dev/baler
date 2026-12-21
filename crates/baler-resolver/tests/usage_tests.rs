use baler_resolver::usage::{packages_in, PackageUse};

fn used(text: &str) -> Vec<(String, usize)> {
    packages_in(text).into_iter().map(|PackageUse { package, line }| (package, line)).collect()
}

fn pair(package: &str, line: usize) -> (String, usize) {
    (package.to_owned(), line)
}

#[test]
fn box_use_names_every_package_in_the_call() {
    let found = used("box::use(dplyr[filter, select], tidyr)");

    assert_eq!(found, [pair("dplyr", 1), pair("tidyr", 1)]);
}

#[test]
fn an_alias_in_box_use_still_names_the_package() {
    assert_eq!(used("box::use(d = dplyr, t = tidyr[pivot_longer])"), [pair("dplyr", 1), pair("tidyr", 1)]);
}

#[test]
fn relative_imports_and_module_paths_are_not_packages() {
    let found = used("box::use(./add[add], ../util, app/logic/data[load])");

    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn namespace_calls_name_a_package() {
    let found = used("x = stringr::str_trim(a)\ny = data.table:::copy(b)");

    assert_eq!(found, [pair("stringr", 1), pair("data.table", 2)]);
}

#[test]
fn box_itself_is_not_a_package() {
    assert!(used("box::use()\nbox::name()").is_empty());
}

#[test]
fn comments_and_strings_are_skipped() {
    let text = "# dplyr::filter(x)\n\"cli::cli_abort\"\n'purrr::map'\nr\"(jsonlite::fromJSON)\"\n\
        R\"--[readr::read_csv]--\"\n`odd::name`\nglue::glue(x) # tibble::tibble()\n";

    assert_eq!(used(text), [pair("glue", 7)]);
}

#[test]
fn a_raw_string_may_hold_a_lone_quote() {
    assert_eq!(used("x = r\"(a \" b)\"\ncli::cli_abort()"), [pair("cli", 2)]);
}

#[test]
fn a_multi_line_call_reports_the_line_of_each_package() {
    let text = "box::use(\n    dplyr[filter],  # keep rows\n    tidyr,\n)\n";

    assert_eq!(used(text), [pair("dplyr", 2), pair("tidyr", 3)]);
}

#[test]
fn an_operator_import_does_not_split_the_item() {
    assert_eq!(used("box::use(magrittr[`%>%`, extract2], cli)"), [pair("magrittr", 1), pair("cli", 1)]);
}

#[test]
fn lines_are_counted_through_multi_line_strings() {
    assert_eq!(used("x = \"a\nb\"\ncli::cli_abort()"), [pair("cli", 3)]);
}
