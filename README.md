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

## Compile XAML views

In a view, declare `xmlns:d="https://doodleui.dev/ui"`. The address names the crates that define Doodle types. Nothing downloads from it. A prefix such as `d:` can reach types defined in different crates. `using:doodle` looks for the exact defining path and misses re-exports.

List `artic` and `doodle-ui` as both dependencies and build dependencies. The app needs the types at run time. The build script needs their registrations to compile the views. Enable `xaml-compiler` only for the build script.

The [fixture app](fixtures/xaml/Cargo.toml) uses the workspace's Artic revision and a local path to Doodle. Copy the `artic` entry from [Doodle's workspace dependencies](Cargo.toml) into your own `[workspace.dependencies]`. Adjust the path to `doodle-ui` relative to your app.

```toml
[dependencies]
artic.workspace = true
doodle-ui = { path = "../../crates/doodle-ui", version = "0.0.0" }

[build-dependencies]
artic = { workspace = true, features = ["xaml-compiler"] }
doodle-ui = { path = "../../crates/doodle-ui", version = "0.0.0", features = ["xaml-compiler"] }
```

In `build.rs`, add the namespace and tell Artic how to reach each defining crate through `doodle`. The generated Rust code can then use paths such as `::doodle::controls` without a direct dependency on `doodle-controls`. If you rename the library, set your own paths after `add_paths`.

```rust
use artic::view::{Extension, compile_dir, crate_paths};
use artic::xaml::{Xaml, namespaces};

fn main() {
    let mut namespaces = namespaces();
    let mut paths = crate_paths();
    doodle::xaml::add_namespaces(&mut namespaces);
    doodle::xaml::add_paths(&mut paths);

    const XAML: Extension = Extension::new(Xaml::EXTENSION);
    let xaml = Xaml::new(namespaces).with_app_crate(env!("CARGO_PKG_NAME"));
    compile_dir("src/views", XAML, &xaml, &paths).unwrap_or_else(|error| error.exit());
}
```

The build script turns each view into a Rust file under `$OUT_DIR/views`. The file keeps the view's path in the crate, with `.rs` in place of `.xaml`. Include it in the app. For `src/views/probes.xaml`:

```rust
mod probes {
    include!(concat!(env!("OUT_DIR"), "/views/src/views/probes.rs"));
}
```

Create the view with `let view = probes::build(&mut tree);`. Here `tree` is an `artic::UiTree`, for example one made with `UiTree::new()`. Each `x:Name` becomes a field in snake case, so `x:Name="lamp"` gives `view.lamp`. See the [fixture app's code](fixtures/xaml/src/main.rs) for the whole program.

The [sample view](fixtures/xaml/src/views/probes.xaml) uses two test controls. Run `cargo test --locked -p doodle-ui --test xaml -- --ignored` from the repository root. The test stages the app and both controls in a temporary workspace and checks that the view builds both children.

## Support

Email [support@wolfware.dev](mailto:support@wolfware.dev) for help. Follow the [security policy](SECURITY.md) to report a vulnerability privately.

## License

Use Doodle under either the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE).
