//! Doodle's XAML namespace and the paths generated Rust code uses.
//!
//! Enable `xaml-compiler` on both build dependencies. In `build.rs`, start
//! with Artic's maps and extend them before compiling the views.
//!
//! ```no_run
//! use artic::view::{Extension, compile_dir, crate_paths};
//! use artic::xaml::{Xaml, namespaces};
//!
//! let mut namespaces = namespaces();
//! let mut paths = crate_paths();
//! doodle::xaml::add_namespaces(&mut namespaces);
//! doodle::xaml::add_paths(&mut paths);
//!
//! const XAML: Extension = Extension::new(Xaml::EXTENSION);
//! let xaml = Xaml::new(namespaces).with_app_crate(env!("CARGO_PKG_NAME"));
//! compile_dir("src/views", XAML, &xaml, &paths).unwrap_or_else(|error| error.exit());
//! ```

use artic::view::CratePaths;
use artic::xaml::NamespaceMap;

const CRATES: [(&str, &str); 3] = [
    ("doodle_core", "::doodle::core"),
    ("doodle_controls", "::doodle::controls"),
    ("doodle_theme", "::doodle::theme"),
];

/// Adds the crates that define Doodle types to `https://doodleui.dev/ui`.
/// Other crates can share this address. Repeated calls keep each crate once.
pub fn add_namespaces(map: &mut NamespaceMap) {
    map.alias("https://doodleui.dev/ui", &CRATES.map(|(name, _)| name));
}

/// Routes generated type references through the `doodle` library.
/// If the app renames the library, set its custom paths after this call.
pub fn add_paths(paths: &mut CratePaths) {
    for (name, path) in CRATES {
        paths.path(name, path);
    }
}
