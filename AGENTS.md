# {baler} and the instructions for coding agents

`{baler}` is another package manager but for `{box}` modules, written in Rust. This tool is responsible not limited to packaging, but also includes tracking of package dependencies and more. Read "Use of AI" in `.github/CONTRIBUTING.md`, as well as its code style and writing style, first. Its rules apply to work you help with.

## Architecture

The details on the architecture of `{baler}` are entailed more on the [documentation](https://baler-dev.github.io/baler/internals/architecture.html) itself. But, in a nutshell, here's the following layout of the main components of this repo: 

-  `crates/baler-cli/`: parses arguments and calls into `baler-core`. Keep it thin, except `baler box`, whose logic lives here.
-  `crates/baler-core/`: the logic behind each command. No `clap` types here.
-  `crates/native-code-handler/` contains the source of authorization of compiled code inside `box-bale` modules. As of the date, C and C++ are supported, and FORTRAN is not yet.
-  `docs/`, contains the description of the base `{baler}`, how `{baler}` works and behaves for users (`reference/`), and then how it works inside (`internals/`).

<!-- ## Things that are easy to get wrong -->

<!-- -  `version.rs` handles module versions (semver). `ver.rs` handles R package versions. -->
<!-- -  Read settings through `settings::current()`, not from environment variables or the config file. -->
<!-- -  When you change a command or flag, update `docs/reference/cli.qmd`. --> 
<!-- -  The `///` comments in `baler-cli/src/lib.rs` are the `--help` text, so write them for users. -->

<!-- Before adding new code, look for something that already does it and extend that. -->

<!--  ## Docs and code stay in step

The pages in `docs/reference/` are the specification of `{baler}`.

**A new feature, or a change in behaviour, needs the maintainer's approval first.**

1.  Write the change in `docs/reference/` only. Touch no code, tests or other files.
2.  Show the wording and wait for an explicit yes. A question or a plan is not approval. If you are unsure, ask again.
3.  Then write the code and tests.

Bug fixes that make the code match the docs can skip these steps. If the docs turn out to be wrong or incomplete, say so and fix them in the same pull request. -->

## Building commands

Here are the following enumerated list to perform such task:

1.  Building — there's only 1 command for this task

    ``` bash
    cargo build --workspace
    ```

2.  Testing

    ``` bash
    cargo test --workspace --tests
    cargo test -p baler-core
    ```

3.  Codegen schema

    ``` bash
    cargo xtask codegen --check
    ```

Here are more of the details during development: 

1.  Some CLI tests require `Rscript` on `PATH`. If R is missing, run the rest with --no-fail-fast, count the tests that fail only because Rscript was not found as skipped, and report how many. Do not edit a test to skip it.
2.  After changing something in `BalerToml` or a type inside it, run `cargo xtask codegen`, instead of editing `artifacts/baler.schema.json` by hand, which is forbidden. 
3.  Do not run `cargo fmt --all`. The tree is not rustfmt-clean, so it rewrites unrelated files.
4.  Run `cargo clippy --workspace --all-targets` and add no new warnings.

And also, running a blanket `cargo update` is forbidden, unless permitted to do so. 

## Unit tests

Here are more guidelines to follow when writing unit tests. 

1.  When writing new unit tests or modify the existing ones, never place them inside the source scripts. Put those tests in the crate's `tests/` folder. Some older files still have `#[cfg(test)]` blocks, so do not add more.

2.  Copy the style of the neighbouring tests, and check that the behaviour is not already covered.

3.  Never touch the real module library. Point `BALER_LIB` or `BALER_HOME` at a scratch directory.

4.  In CLI tests, set variables on the child process with `.env(...)`.

5.  In `baler-core` tests, environment variables are shared between threads. Hold a lock such as `ENV_LOCK` while changing them.

6.  Code that users can see comes with a test.

7.  A change must work on Linux, macOS and Windows.

## Error messages

-  Name the file, key or value at fault, and say what to do next.
-  Where one check can find several problems, report them together.

## Code style

The coding style is written in the the `CONTRIBUTING` guide. Please, refer to this [section](./.github/CONTRIBUTING.md#code-style) for the details.

## Prose

Please read the [writing style](./.github/CONTRIBUTING.md#writing-style) to see more details. 

## Limits

-  Do not push to `main`, merge, tag or publish a release.
-  Do not open issues or pull requests, or post comments, unless the maintainer asks.
-  Ask before you add a dependency, or change `.github/workflows/`, `scripts/install.*` or the `baler.toml` / `baler.lock` formats.
-  Do not delete, skip or weaken a test to make it pass. Say what fails.
-  Do not report a command as passing unless you ran it.
-  Never print or log a token. Send `GITHUB_TOKEN` and `GITLAB_TOKEN` only to their own hosts.
