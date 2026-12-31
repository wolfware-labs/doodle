# Doodle

Doodle is a UI controls library. It is at an early stage: this repository holds the workspace and no controls yet. [Artic](https://github.com/wolfware-labs/artic) is the framework it supports today.

The package will be `doodle-ui` and its Rust library name is `doodle`. It is not on crates.io yet.

## Build locally

Install [rustup](https://rustup.rs) and run these commands from the repository root.

```sh
cargo build --locked --workspace --all-targets
cargo test --locked --workspace
```

See [the crate layout](docs/architecture.md) and [the contributor guide](CONTRIBUTING.md).

## Support

Email [support@wolfware.dev](mailto:support@wolfware.dev) for help. Follow the [security policy](SECURITY.md) to report a vulnerability privately.

## License

Use Doodle under either the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE).
