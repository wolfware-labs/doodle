# Contributing to Doodle

Follow the [Code of Conduct](CODE_OF_CONDUCT.md). Report security problems [privately](SECURITY.md). For other bugs, include a minimal example and the revisions you used.

## Setup

Install [rustup](https://rustup.rs), clone the repository and open the repository root. The [toolchain file](rust-toolchain.toml) selects Rust, rustfmt and Clippy. See [the architecture](docs/architecture.md) for the crate layout and dependency rules.

## Checks

Run the commands from the repository root. Each pull request runs all seven jobs, including when you change its base. All seven also run on `main` after each merge. Deny also runs weekly.

Deny uses [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) 0.20.2 to check the dependency rules in [deny.toml](deny.toml). Install it with `cargo install --locked cargo-deny@0.20.2`.

Lint also needs [jq](https://jqlang.org). On Windows, run its script in Git Bash.

| Job | Local command |
| --- | --- |
| Test (ubuntu-latest) | `cargo build --locked --workspace --all-targets` then `cargo test --locked -p doodle-test --test harness -- --nocapture` then `cargo test --locked --workspace --no-fail-fast` then `cargo test --locked -p doodle-ui --test xaml -- --ignored` |
| Test (macos-latest) | `cargo build --locked --workspace --all-targets` then `cargo test --locked -p doodle-test --test harness -- --nocapture` then `cargo test --locked --workspace --no-fail-fast` |
| Test (windows-latest) | `cargo build --locked --workspace --all-targets` then `cargo test --locked -p doodle-test --test harness -- --nocapture` then `cargo test --locked --workspace --no-fail-fast` |
| Lint | `cargo fmt --all --check` then `bash .github/actions/setup-lavapipe/test.sh` then `cargo clippy --locked --workspace --all-targets -- -D warnings` |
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

### Benchmarks

Start with [the swatch benchmark](crates/doodle-test/benches/swatch.rs). Call `doodle_test::bench::control` with a name, a size, how many elements layout places, the builder from the control's tests, a list of at least two values and a function that sets one of them. The harness goes through the values in order. Each has to change something, and they should cost about the same. Put the file in the crate's `benches` folder. In its `Cargo.toml`, add a `[[bench]]` entry with `harness = false`, and add `doodle-test`, `criterion` and `artic-render` (for the size) to the dev-dependencies. A crate outside this workspace needs the same Criterion version as `doodle-test`, because `control` takes Criterion's own type. CI picks it up without a workflow change. Code in `doodle-engine` needs no tree and uses [Criterion](https://docs.rs/criterion) directly.

Each control gets six results: `build`, `layout_cold`, `layout_again`, `draw`, `update` and `update_accessible`. `update` leaves out the work for a screen reader, and `update_accessible` includes it. [The harness](crates/doodle-test/src/bench.rs) describes what each one times. It fails before timing anything if layout does not place the control, the number of elements is wrong, nothing is drawn, a value causes no work, a value draws differently the second time or setting the values leaves signals or effects behind.

CI runs each benchmark once to catch failures. It compares no times, because shared runners are too noisy. Compare two commits on one machine, with other programs closed and a laptop plugged in. Both commits must have the benchmark. Use one checkout with no uncommitted changes, so both runs share the saved results in `target`.

```sh
git switch --detach origin/main
cargo bench --locked -p doodle-test --bench swatch -- --save-baseline main
cargo bench --locked -p doodle-test --bench swatch -- --baseline main
git switch -
cargo bench --locked -p doodle-test --bench swatch -- --baseline main
```

The second run compares `main` with itself. Any change it reports is noise. If that is more than a few percent, wait until the machine is quiet and start again. In the last run, count a difference only if Criterion reports it as a change, it is larger than the noise of the same benchmark and it appears again when you repeat all the steps. Give both figures in the pull request.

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
