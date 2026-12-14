# Contributing to {baler}

## Building

First, you need to know that `{baler}` pins its toolchain via `rust-toolchain.toml`, so a plain `cargo build` uses the right stable toolchain automatically.

``` bash
cargo build --workspace
cargo test --workspace
```

Enable the GitHub-install path while working on it:

``` bash
cargo build --workspace --features baler-core/network
```

## Ways to contribute

This section also explains the structure where the things live. 

-  Add a new CLI surface under `crates/baler-cli/src/commands/`. Keep it a thin wrapper that parses arguments and calls into `baler-core`.
-  Put the actual logic in `crates/baler-core/src/ops/`, which also mirrors the command name.
-  Anything that touches CRAN goes in `crates/baler-core/src/cran/`.
-  Archive read/write goes in `crates/baler-core/src/formats/`.

This split exists so `baler-core` stays usable outside the CLI. Don't reach into `clap` types from inside `ops/`.

## Code style

You must follow the preferred style, including AI agents must follow these: 

-  Four spaces for indentation, in every language.
-  No extra spaces to align assignments, arguments or `case_when` arms.
-  In R code, the assignment operator must be `=`, not `<-`.
-  No new `.unwrap()` outside tests. Return an error with context.
-  Minimize comment usage (no theoretical limit, yet). Preferably to explain why, not what or how.
-  A doc comment covers only what the signature cannot tell the caller. The `--help` text is the exception.
-  Comments describe the code as it is now, with no history, conversation or future plans.

## Writing style

The `{box}` modules branded by `{baler}` is called `box-bale` modules. The nane is provisional, and requested to not invent another name, yet. When you refer an R package, always place curly braces inside backticks, e.g. `{box}` and `{dplyr}`. On the other hand, Rust crates take backticks only. Mimimize the word "result" in prose when a more specific noun exists. Use sentence case for headings.

When you describe the name items in bullet form, use `-` not `*`, then followed by two spaces. For the nested lists, it is advised to use 4 spaces. When you write a code inside a code block, it is three backticks then put a space between it and then the name of the language, so write it as follows ``` r. For a change users will notice, add one entry per feature under `# Development version` in `CHANGELOG.md`, once the feature is complete. Headings are optional, so use what suits the release. If there is a pull request, refer to it, such as (#35).

## Docs

This site is built on Quarto website rooted at `docs/`. Preview it locally with:

``` bash
quarto preview docs
```

It's rebuilt and deployed by `.github/workflows/docs.yml` on every push to `main` that touches `docs/**`.

## Use of AI

You may use AI tools to work on `{baler}`. These rules apply to everyone, including the maintainer. Coding agents also must read [this](../AGENTS.md).

-  You are responsible for what you submit, whoever or whatever wrote it.
-  Read and test your change before you open a pull request. Be ready to explain it.
-  Write issues, pull request descriptions and replies yourself. AI help with translation or grammar is fine.
-  Disclose the AI usage in the pull request if AI wrote a substantial part of the change.
-  An AI agent does not merge, push to `main`, nor publish a release.

Pull requests and issues that no person has checked may be closed.

## Changelog

User-facing changes go in `CHANGELOG.md` at the repo root.
