# Contributing to Doodle

Follow the [Code of Conduct](CODE_OF_CONDUCT.md). Report security problems [privately](SECURITY.md). For other bugs, include a minimal example and the revisions you used.

## Setup

Install [rustup](https://rustup.rs), clone the repository and open the repository root. The [toolchain file](rust-toolchain.toml) selects Rust, rustfmt and Clippy. See [the architecture](docs/architecture.md) for the crate layout and dependency rules.

## Checks

Run these commands from the repository root before opening a pull request.

```sh
cargo build --locked --workspace --all-targets
cargo test --locked --workspace
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps
```

In PowerShell, set `$env:RUSTDOCFLAGS = "-D warnings"` before running the last Cargo command.

## Pull requests and commits

Keep each pull request focused on one issue. Link it with `Closes #<number>` when the change completes the issue. Test changes in behavior and update the affected documentation. A new control must meet the [control checklist](docs/spec/01-vocabulary.md#control-checklist).

Sign commits. Use [Conventional Commits](https://www.conventionalcommits.org/) for commits and pull request titles. For example, `docs(core): explain property groups` uses the crate name without the `doodle-` prefix. Omit the scope for workspace changes. Use a lowercase imperative summary with no trailing period. Keep the subject within 72 characters and explain why in the body.

## Contributor License Agreement

Read the [Contributor License Agreement](CLA.md) before contributing. Each contributor signs once. On your first pull request, follow the bot’s link and reply with the exact sentence it requests. The check covers authors and coauthors. Send questions to [legal@wolfware.dev](mailto:legal@wolfware.dev).

## License

You retain copyright in your contributions. By contributing, you agree to license them under both the [MIT License](LICENSE-MIT) and the [Apache License 2.0](LICENSE-APACHE).
