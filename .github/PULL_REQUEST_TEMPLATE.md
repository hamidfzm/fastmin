### All Submissions:

* [ ] Have you checked to ensure there aren't other open [Pull Requests](../pulls) for the same update/change?
* [ ] Does the PR title follow [Conventional Commits](https://www.conventionalcommits.org/) (e.g. `fix(html): ...`)?
* [ ] If it fixes an issue, does the description say `Closes #N`?

<!-- You can erase any parts of this template not applicable to your Pull Request. -->

### Checks:

1. [ ] Do `cargo test --workspace` and `python -m unittest discover -s tests` pass?
2. [ ] Have you run `cargo fmt`?
3. [ ] If the Python API changed, did you update `python/fastmin/_fastmin.pyi` (`python -m mypy.stubtest fastmin` passes)?

### Changes to Minified Output:

* [ ] Have you added an explanation of what your changes do and why you'd like us to include them?
* [ ] Have you written new tests for your changes, as applicable?
* [ ] Is the minified output still equivalent to the input (no change in how a browser renders or runs it)?
