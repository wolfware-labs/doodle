# Contributing to Doodle

Follow the [Code of Conduct](CODE_OF_CONDUCT.md). Report security problems [privately](SECURITY.md). For other bugs, include a minimal example and the revisions you used.

## Setup

Install [rustup](https://rustup.rs), clone the repository and open the repository root. The [toolchain file](rust-toolchain.toml) selects Rust, rustfmt and Clippy. See [the architecture](docs/architecture.md) for the crate layout and dependency rules.

## Checks

Run the commands from the repository root. Each pull request runs all seven jobs, including when you change its base. All seven also run on `main` after each merge. Deny also runs weekly.

The Artic update script and its tests in Lint need Python 3.11 or later. They use only the Python standard library. The tests also need Git and `ssh-keygen`.

Deny uses [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) 0.20.2 to check the dependency rules in [deny.toml](deny.toml). Install it with `cargo install --locked cargo-deny@0.20.2`.

Lint also needs [jq](https://jqlang.org). On Windows, run its script in Git Bash.

| Job | Local command |
| --- | --- |
| Test (ubuntu-latest) | `cargo build --locked --workspace --all-targets` then `cargo test --locked -p doodle-test --test harness -- --nocapture` then `cargo test --locked --workspace --no-fail-fast` then `cargo test --locked -p doodle-ui --test xaml -- --ignored` |
| Test (macos-latest) | `cargo build --locked --workspace --all-targets` then `cargo test --locked -p doodle-test --test harness -- --nocapture` then `cargo test --locked --workspace --no-fail-fast` |
| Test (windows-latest) | `cargo build --locked --workspace --all-targets` then `cargo test --locked -p doodle-test --test harness -- --nocapture` then `cargo test --locked --workspace --no-fail-fast` |
| Lint | `cargo fmt --all --check` then `bash .github/actions/setup-lavapipe/test.sh` then `python3 -I -B tools/test_artic_pin.py` then `cargo clippy --locked --workspace --all-targets -- -D warnings` |
| Docs | `RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps --features doodle-ui/xaml-compiler` |
| Deny | `cargo deny --locked check` |
| Benches | `cargo bench --locked --workspace --bench '*' -- --test` |

For the Test jobs, set `ARTIC_REQUIRE_GPU=1` so image tests fail if they cannot draw. Leave `ARTIC_UPDATE_GOLDENS` unset. Linux and Windows runners use lavapipe, a Vulkan driver that runs on the CPU. The macOS runner uses Metal.

On Windows with a working GPU, leave `WGPU_BACKEND` and `WGPU_ADAPTER_NAME` unset. To use lavapipe there instead, install it first, as [Artic's setup action](https://github.com/wolfware-labs/artic/blob/main/.github/actions/setup-lavapipe/action.yml) does. CI runs that action at the Artic revision in [Cargo.toml](Cargo.toml). Then select it in PowerShell with `$env:WGPU_BACKEND = "vulkan"` and `$env:WGPU_ADAPTER_NAME = "llvmpipe"`.

In PowerShell, set `$env:ARTIC_REQUIRE_GPU = "1"` before testing. For Docs, set `$env:RUSTDOCFLAGS = "-D warnings"` and run `cargo doc --locked --workspace --no-deps --features doodle-ui/xaml-compiler`.

### Golden images and accessibility

Start with [the swatch tests](crates/doodle-test/tests/harness.rs). Build the control and its children in the supplied tree. Return the root handle or node ID. In a separate test, pass the size and builder to `doodle_test::describe` and check the roles, labels, values and states in the returned tree. That test runs even without a GPU.

For the image test, call `doodle_test::looks` inside `artic_vello::testing::with_renderer`. Check the result of `looks` inside the closure. Pass only an unavailable adapter to `artic_test::require::no_gpu`. Use `Matrix::Full` for a control's appearance and `Matrix::One` for cases independent of visual settings. Both currently run the default setting once.

Pass `|stem| artic_test::golden!(stem)` to store each PNG in the calling crate's `tests/goldens` folder. Give each test in a crate a unique image name so a passing test cannot remove another test’s failure images. The default allows up to 0.1% of pixels to differ. For text, import `artic_test::golden::Tolerance` and use `|stem| artic_test::golden!(stem).with_tolerance(Tolerance::text())` to allow 0.6% for differences along glyph edges.

Run the test with updates off first. Each Test job also runs this command to show the adapter in the log.

```sh
cargo test --locked -p doodle-test --test harness -- --nocapture
```

Compare the expected PNG with `*.actual.png` beside it. Red pixels in `*.diff.png` mark differences. A size mismatch produces only the actual image. On CI, download the failed platform's `goldens-<OS>` artifact. If a change is intentional, show the maintainer both images, explain why and get approval before replacing the expected image.

For a first recording or an approved change, select the package, test target and exact test name. This example writes `swatch.png`. Check every image the test covers first, since one run writes all of them. When every failed image is missing, the test prints this command for its own package, in Unix shell form. In PowerShell, use the block below with the printed package and test name.

```sh
ARTIC_REQUIRE_GPU=1 ARTIC_UPDATE_GOLDENS=1 cargo test --locked -p doodle-test --test harness -- swatch_golden --exact --nocapture
```

In PowerShell, the variables stay set for the whole session, so run the last line before repeating the test even if recording fails.

```powershell
$env:ARTIC_REQUIRE_GPU = "1"
$env:ARTIC_UPDATE_GOLDENS = "1"
cargo test --locked -p doodle-test --test harness -- swatch_golden --exact --nocapture
Remove-Item Env:ARTIC_UPDATE_GOLDENS
```

Review the PNGs and rerun the first command with updates off. Commit only the expected images.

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

## Updating Artic

Give each Artic revision its own pull request. Start on a clean branch from the latest `main`. Install the [GitHub CLI](https://cli.github.com) and sign in with it.

Run these commands from the repository root in Bash. On Windows, use `py -3` if `python3` is not available. Stop if a command fails.

```sh
revision=$(gh api --hostname github.com repos/wolfware-labs/artic/git/ref/heads/main --jq .object.sha)
python3 -I -B tools/artic_pin.py prepare "$revision"
git diff -- Cargo.toml Cargo.lock
```

To try a specific commit on Artic’s `main`, set `revision` to its full 40-character SHA instead of running the first command. If `prepare` reports an unchanged revision, stop. `prepare` refuses older or divergent revisions. If dependency resolution fails, it restores both files. If `prepare` is killed, run `git restore Cargo.toml Cargo.lock` and start it again.

Review the diff before you build the new code. All Artic entries must share the new revision and version. If Artic needs a newer version of a package it already shares with Doodle, Cargo takes the newest one that fits. `prepare` lists every package outside Artic that was added, removed or changed, and refuses none of them. Check that Artic explains each change, and look up when each new version was published. A very recent release may still be withdrawn.

If Artic starts to need a newer version of a package that only Doodle used, Cargo stops and says which version it is locked to. Run `cargo update -p <package>` in a separate pull request first.

Then check the crates:

```sh
python3 -I -B tools/artic_pin.py check
```

`check` builds and tests one crate at a time, each after the workspace crates it depends on. It requires a graphics driver and disables golden image updates. Fix the first failure and run it again. If an image differs, ask for review before changing the golden.

Run the [workspace checks](#checks) before opening the pull request.

## Pull requests and commits

Keep each pull request focused on one issue. Link it with `Closes #<number>` when the change completes the issue. Test changes in behavior and update the affected documentation. A new control must meet the [control checklist](docs/spec/01-vocabulary.md#control-checklist).

Sign commits. Use [Conventional Commits](https://www.conventionalcommits.org/) for commits and pull request titles. For example, `docs(core): explain property groups` uses the crate name without the `doodle-` prefix. Omit the scope for workspace changes. Use a lowercase imperative summary with no trailing period. Keep the subject within 72 characters and explain why in the body.

## Contributor License Agreement

Read the [Contributor License Agreement](CLA.md) before contributing. Each contributor signs once. On your first pull request, follow the bot’s link and reply with the exact sentence it requests. The check covers authors and coauthors. Send questions to [legal@wolfware.dev](mailto:legal@wolfware.dev).

## License

You retain copyright in your contributions. By contributing, you agree to license them under both the [MIT License](LICENSE-MIT) and the [Apache License 2.0](LICENSE-APACHE).
