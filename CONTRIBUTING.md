# Contributing to Doodle

Follow the [Code of Conduct](CODE_OF_CONDUCT.md). Report security problems [privately](SECURITY.md). For other bugs, include a minimal example and the revisions you used.

## Setup

Install [rustup](https://rustup.rs), clone the repository and open the repository root. The [toolchain file](rust-toolchain.toml) selects Rust, rustfmt and Clippy. See [the architecture](docs/architecture.md) for the crate layout and dependency rules.

## Checks

Run the commands from the repository root. Each pull request runs all six jobs, including when you change its base. All six also run on `main` after each merge. Deny also runs weekly.

Deny uses [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) 0.20.2 to check the dependency rules in [deny.toml](deny.toml). Install it with `cargo install --locked cargo-deny@0.20.2`.

| Job | Local command |
| --- | --- |
| Test (ubuntu-latest) | `cargo build --locked --workspace --all-targets` then `cargo test --locked --workspace` |
| Test (macos-latest) | `cargo build --locked --workspace --all-targets` then `cargo test --locked --workspace` |
| Test (windows-latest) | `cargo build --locked --workspace --all-targets` then `cargo test --locked --workspace` |
| Lint | `cargo fmt --all --check` then `cargo clippy --locked --workspace --all-targets -- -D warnings` |
| Docs | `RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps` |
| Deny | `cargo deny --locked check` |

For the Test jobs, set `ARTIC_REQUIRE_GPU=1` so image tests fail if they cannot draw. Leave `ARTIC_UPDATE_GOLDENS` unset. Linux and Windows runners use lavapipe, a Vulkan driver that runs on the CPU. The macOS runner uses Metal.

On Windows with a working GPU, leave `WGPU_BACKEND` and `WGPU_ADAPTER_NAME` unset. To use lavapipe there instead, install it first, as [Artic's setup action](https://github.com/wolfware-labs/artic/blob/33470c9f8c1409b266392192add072e8b51bc363/.github/actions/setup-lavapipe/action.yml) does. Then select it in PowerShell with `$env:WGPU_BACKEND = "vulkan"` and `$env:WGPU_ADAPTER_NAME = "llvmpipe"`.

In PowerShell, set `$env:ARTIC_REQUIRE_GPU = "1"` before testing. For Docs, set `$env:RUSTDOCFLAGS = "-D warnings"` and run `cargo doc --locked --workspace --no-deps`.

### Mutation testing

Petri is a service that runs mutation tests on its own machines. Its `petri/mutants` check covers the lines your pull request changes. For a fork, an organization admin or code owner must approve the exact revision with `/petri run <full head sha>`. Each mutant runs the workspace tests so a control can catch a change in the engine.

A survivor means the tests still passed with the change. The check fails and shows the file, line and replacement. A change that cannot compile is unviable. Petri lists timeouts and lets them pass. Investigate a timeout or a failed baseline before drawing conclusions about coverage.

To reproduce a survivor, use [cargo-mutants](https://mutants.rs) 27.1.0 and a GPU or lavapipe. Install it with `cargo install --locked cargo-mutants@27.1.0`. Start in a clean, disposable checkout of the pull request head with an up-to-date `origin/main`. The last command changes files in place. Run each command in Bash and stop if one fails.

```sh
unset ARTIC_REQUIRE_GPU ARTIC_UPDATE_GOLDENS
ARTIC_REQUIRE_GPU=1 cargo test --locked --workspace
git diff origin/main...HEAD > pr.diff
cargo mutants --workspace --in-diff pr.diff --list
cargo mutants --workspace --in-diff pr.diff --in-place
```

The first test run requires the driver so you can check that image tests run. During mutation testing Petri leaves `ARTIC_REQUIRE_GPU` unset. A driver failure could otherwise make every mutant look caught. Keep image updates off.

For example, if Petri reports `crates/doodle-engine/src/lib.rs:12:7: replace < with <= in below`, add `--re '^crates/doodle-engine/src/lib\.rs:12:7: replace < with <= in below$'` to both `cargo mutants` commands. Use the exact name in your report and escape regular expression characters. Check that the list shows exactly one match.

If the test covers only inputs above and below the limit, both comparisons give the same answers. Add an assertion for a value equal to the limit, then rerun the mutant. A filtered run cannot clear the pull request.

## Pull requests and commits

Keep each pull request focused on one issue. Link it with `Closes #<number>` when the change completes the issue. Test changes in behavior and update the affected documentation. A new control must meet the [control checklist](docs/spec/01-vocabulary.md#control-checklist).

Sign commits. Use [Conventional Commits](https://www.conventionalcommits.org/) for commits and pull request titles. For example, `docs(core): explain property groups` uses the crate name without the `doodle-` prefix. Omit the scope for workspace changes. Use a lowercase imperative summary with no trailing period. Keep the subject within 72 characters and explain why in the body.

## Contributor License Agreement

Read the [Contributor License Agreement](CLA.md) before contributing. Each contributor signs once. On your first pull request, follow the bot’s link and reply with the exact sentence it requests. The check covers authors and coauthors. Send questions to [legal@wolfware.dev](mailto:legal@wolfware.dev).

## License

You retain copyright in your contributions. By contributing, you agree to license them under both the [MIT License](LICENSE-MIT) and the [Apache License 2.0](LICENSE-APACHE).
