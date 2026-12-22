# baler <img src="docs/images/baler.png" align="right" height="160"/>

[![Build](https://github.com/baler-dev/baler/actions/workflows/build.yml/badge.svg)](https://github.com/baler-dev/baler/actions/workflows/build.yml)
[![Tests](https://github.com/baler-dev/baler/actions/workflows/test.yml/badge.svg)](https://github.com/baler-dev/baler/actions/workflows/test.yml)
[![Release](https://img.shields.io/github/v/release/baler-dev/baler)](https://github.com/baler-dev/baler/releases)
[![License](https://img.shields.io/github/license/baler-dev/baler)](https://github.com/baler-dev/baler/blob/main/LICENSE.md)

> Let's give [{box}](https://klmr.me/box/) modules an opportunity to be a package!

`{baler}`, formerly [{carrier}](https://github.com/joshuamarie/carrier), is another package manager for R, built in Rust, exclusive for `{box}` modules. There's no formal name for this type of package yet (since you cannot call it an *R package* — it is already reserved for CRAN-style R packages), so call them `box-bale` modules for now. The task it handles involve primarily distribution — bundling, installation, tracking of dependencies, etc. The entire main purpose of `{baler}` is to make the packaging for `{box}` modules possible and to be easily distributed. The interface of `{baler}` is similar to that Python's `pip` or `conda`, or Rust's `cargo` itself. Visit the following website for more details:

-  [The official documentation](https://klmr.me/box/)
-  [The book](https://modules-in-r.joshuamarie.com/)

To get an explanation of how `{box}` modules work. 

## Installation

`{baler}` is built in Rust with thin wrapper command line interface (CLI) tool. Pre-built binaries for Linux, MacOS, and Windows are available on the [Releases page](https://github.com/baler-dev/baler/releases). On the other hand, the installation is done in one way through the Shell installers. 

1.  On Linux / macOS:

    ``` bash
    curl -sSL https://raw.githubusercontent.com/baler-dev/baler/refs/heads/main/scripts/install.sh | bash
    ```

2.  On Windows: 

    ``` powershell
    powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/baler-dev/baler/refs/heads/main/scripts/install.ps1 | iex"
    ```

To install a specific version, use the installer published with that release: 

``` bash
# Replace v0.1.0 with another version
# See the changelog to check the written version
curl -LsSf https://github.com/baler-dev/baler/releases/download/v0.1.0/baler-installer.sh | bash
```

``` powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/baler-dev/baler/releases/download/v0.1.0/baler-installer.ps1 | iex"
```

To install the development version of `{baler}` from GitHub, one requires [Rust](https://www.rust-lang.org/tools/install) (stable toolchain), particularly toolchains namely `rustc` and `cargo` on your system to compile it from source.

``` bash
cargo install --git https://github.com/baler-dev/baler
```

Then install the patched `{box}` R package to load the `box-bale` modules. The patches for `{baler}` support live in a fork and haven't made it into upstream yet. Releases ship the fork already built for Linux, macOS and Windows (for the current and the previous R version), and `{baler}` installs the one that matches your R version and platform, so no compiler is needed:

``` bash
baler box install
```

If you have `{box]` installed prior to this, pass `--force` to mask the current `{box}` with `{box}` with `{baler}` support. Then, check the installation with `baler box status`. See the [installation guide](https://baler-dev.github.io/baler/installation.html#the-box-fork) for the details. If a release has no build for your platform or R version, compile the fork instead:

``` r
# install.packages('pak')
# This needs compilation
pak::pak("joshuamarie/box@feature/baler-support")
```

## Requirements

The idea for distributable `{box}` modules is simple, really — you just need few requirements. Similar to Python and R packages, the usual structure of `box-bale` modules ALWAYS has the metadata file called `baler.toml`, an analogue of `DESCRIPTION` for R packages or `pyproject.toml` for Python packages. Then, the `__init__.r` file, placed under the main directory of the source folder, serves as an entry point of the main source, and it is needed for `{baler}`. You need this as it is similar to `NAMESPACE` from traditional CRAN-style packages. Take note that you don't literally need this on the submodules, unless you want to mark them as modules as well. 

Here's an example structure of the module: 

```
<some-dir-name>/
├── baler.toml   
├── README.md
└── <source-folder>/
    ├── __init__.r
    ├── mod.r
    ├── mod2.r
    └── <submod>/
        ├── __init__.r
        ├── example.r
        └── ...
```

And the structure can go deeper than this. If you know the structure of Python packages well enough, this feels familiar to you. 

## CLI Usage: How it works

`{baler}` has few commands that you need to know as a starter to manage the modules. To know more about the commands in `{baler}` and their functionalities, simply go to the [CLI page](https://baler-dev.github.io/baler/reference/cli.html). 

*Note: `<name-of-the-module>` is a placeholder. Please, apply a valid name.*

1.  Either initiate an R module with `baler.toml` metadata file by own, or use `baler init <name-of-the-module>` command: 

    ``` bash
    baler init <name-of-the-module>
    ```

    *Here are more [details](https://baler-dev.github.io/baler/reference/cli.html#the-current-directory) when `baler init` has an empty argument.* 

2.  Bundle the module from the top of the directory with:

    ``` bash
    baler bundle .
    ```

    No need to pass any argument, especially `.`, since the default `<path>` argument is the current directory `.`, no additional flags to be passed.

3.  Install from an archive, a local project directory, or GitHub:

    ``` bash
    baler install --path path/of/the/module_0.1.0.tar.gz
    baler install --path .
    # The prefixed one supported in v0.4.0
    baler install --git https://github.com/username/repo
    baler install --git gh:username/repo
    ```

    *Note: Running `baler install <module>`, where `<module>` is just a bare name, no prefixes or whatsoever, is valid but reserved for installation of packages from a registry or a remote repository. `{baler}` is still at its early stage, and I would like to hear words from you, feedback is very welcome. Also, there are plenty of ways to install a module from a GitHub repo, so please read the [docs](https://baler-dev.github.io/baler/reference/cli.html#module-installation) to know more.*

4.  Remove the installed module

    ``` bash
    baler remove <name-of-the-module>
    ```

    *Flag `--force` if you want to skip the prompt*

5.  Optional: Pin those R package versions so later installs reproduce them:

    ``` bash
    baler lock .
    ```

    Like `baler bundle`, no need to pass especially `.`.

<!-- *You already encountered `baler box install` at the installation section above, and technically it is not part of how `{baler}` works, it only brings one of the miscellaneous things* -->

## Using installed modules

There are patches along the source code of the [forked version of `{box}`](https://github.com/joshuamarie/box/tree/feature/baler-support). This way, installed `box-bale` modules syncs with `{box}` R package, inheriting the whole semantics, including the syntax. The `box::use()` call automatically resolves the path where the installed `box-bale` modules belong.

Try `{convert}` module, which belongs to `convert-proj` from the `examples/`. First, install it by running 

``` shell
# The prefixed version is 
# available in v0.4.0 and above
`baler install --git gh:baler-dev/baler --module-dir examples/modules`
```

Then use it within R: 

``` r
box::use(cv = convert)
cv$mass$mass_conversion_table(1000)
#>
#>  Mass conversion table for 1000 kg
#>  -----------------------------------
#>  mg         : 1e+09
#>  g          : 1e+06
#>  kg         : 1000
#>  t          : 1
#>  oz         : 35274
#>  lb         : 2204.62
#>  st         : 157.473
#>  ton_us     : 1.10231
#>  ct         : 5e+06
#>  amu        : 6.02214e+29
#>  -----------------------------------
#>
```
