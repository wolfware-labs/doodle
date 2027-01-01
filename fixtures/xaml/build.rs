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
