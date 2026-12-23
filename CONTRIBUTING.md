# Contributing to fastmin

Thanks for your interest in contributing!

## Development Setup

You need Rust stable and Python 3.11 or newer.

```bash
git clone https://github.com/hamidfzm/fastmin.git
cd fastmin
python -m venv .venv
.venv/bin/pip install .
```

`pip install .` builds the Rust extension with [maturin](https://www.maturin.rs) and installs it into the virtual environment. Run it again after changing Rust code.

## Development Commands

```bash
cargo test --workspace                          # Rust tests
cargo fmt                                       # Format Rust code (rustfmt.toml)
.venv/bin/python -m unittest discover -s tests  # Python tests, against the installed build
.venv/bin/pip install mypy && .venv/bin/python -m mypy.stubtest fastmin  # Check the type stub matches the module
```

The Python tests include `tools/verify/cases.jsonl`, a corpus of inputs whose minified output was checked in a browser to behave like the input. [docs/differences.md](docs/differences.md) describes how those cases were verified and how the output differs from minify-html.

Packagers can also build and test from the source distribution. `maturin sdist` writes it to `target/wheels/`; it carries `tests/` and the data they read, and CI checks that the tests pass from an unpacked copy.

## Conventions

- **Commits and PR titles**: [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix(html):`, `perf:`, `docs:`, `test:`, `chore:`). PRs are squash merged, so the PR title becomes the commit on `main`; CI checks the title and labels the PR for the release notes. A breaking change also needs the `breaking` label.
- **No new dependencies**: the minifier crates (`crates/html`, `crates/css`, `crates/js`) use only the Rust standard library. Only the Python module depends on other crates (PyO3, and mimalloc on musl).
- **Output must stay equivalent**: a change to the minified output needs a test showing the input and the expected output, and must not change how a browser renders or runs the page.
- **Type stub**: if the Python API changes, update `python/fastmin/_fastmin.pyi`.

## Workflow

1. Check the [GitHub Issues](https://github.com/hamidfzm/fastmin/issues) for open tasks, or open one first for a larger change.
2. Create a branch from `main` (e.g. `fix/nested-tables`).
3. Make your changes and run the checks above.
4. Open a pull request using the [PR template](.github/PULL_REQUEST_TEMPLATE.md) and include `Closes #N` when it fixes an issue.

`main` only accepts changes through pull requests, with a linear history, after the build and test checks on every platform pass.

## Releases

Once CI is green on `main`, the maintainer releases by running the **Create Release** workflow (`.github/workflows/create-release.yml`) from the Actions tab on `main` with the new version, e.g. `0.1.2`. It sets the version in `Cargo.toml`, `pyproject.toml` and `Cargo.lock`, then pushes that commit to `main` together with the `vX.Y.Z` tag, using the `RELEASE_DEPLOY_KEY` deploy key. The tag runs `.github/workflows/CI.yml`, which builds the wheels and the sdist, publishes them to PyPI with trusted publishing, and creates the GitHub release with notes generated from the merged PRs.

If Create Release fails, run it again with the same version. Once the tag exists, re-run the failed jobs of the tag's CI run instead.

## Reporting Issues

- **Bugs**: use the [bug report template](.github/ISSUE_TEMPLATE/bug_report.yml).
- **Features**: use the [feature request template](.github/ISSUE_TEMPLATE/feature_request.yml).
- **Security**: see [SECURITY.md](SECURITY.md); do **not** open public issues for vulnerabilities.

## License

By contributing, you agree that your contributions will be licensed under the [MIT License](LICENSE).
