
# Demo module: Calculus in R

This is a sibling `box-bale` module of another demo called `{convert}`,
which this module involves compiled codes containing small set of
functions featuring calculus.

## Requirements

If you wanna try out this package, you only gonna need the following
requirements:

- R (\>= 4.1.0)
- Rtools toolchain (since it requires compilation)
- `{baler}` binary (see
  [installation](https://baler-dev.github.io/baler/installation.html)
  for details)
- `{box}` R package by installing it through `baler box install` (or
  click
  [here](https://baler-dev.github.io/baler/installation.html#the-box-fork)
  for more details)

## Installation

The installation is long and verbose (if you consider the number of
flags to pass), but it’s no-brainer.

``` bash
baler install -i --git https://github.com/baler-dev/baler --module-dir examples/modules/rcalc
# or
baler install --git https://github.com/baler-dev/baler --branch main --module-dir examples/modules/rcalc --install-deps
```

> `-i` is a short term of `--install-deps` and this is available in
> `{baler}` version 0.3.0 or greater.

## Usage

To load the installed `box-bale` module, don’t use `library()` (or any
of its derived functions like `require()`, not even `::`, and other 3rd
party packages like `{import}`), you must only use `box::use()`, then
you can load/attach the module in few (to several) ways:

``` r
box::use(
    rcalc, 
    rcalc/spline,            # or rcalc[spline]
    rcalc[quad, brentq],  
    # rc = rcalc if you wanna put an alias
)
```

1.  First example: Let’s find the root of the function $x^2 - 4$ using
    Brent’s method:

    ``` r
    rcalc$brentq(\(x) x^2 - 4, 0, 5)
    ```

        #> $root
        #> [1] 2
        #> 
        #> $converged
        #> [1] TRUE

    Bonus: Also since you qualify `brentq()`, you can directly use its
    import instead:

    ``` r
    brentq(\(x) x^2 - 4, 0, 5)
    ```

        #> $root
        #> [1] 2
        #> 
        #> $converged
        #> [1] TRUE

2.  Find the integral of $f(x) = x^2$ from 0 to 5

    ``` r
    rcalc$quad(\(x) x^2, 0, 5)
    ```

        #> $value
        #> [1] 41.66667
        #> 
        #> $evaluations
        #> [1] 5
