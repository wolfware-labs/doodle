//! Theme keys and their semantic colors in Doodle Specification 1.

use artic_registry::linkme;

/// Writes the enum and its list from the same names, so that no role can be missing from the list.
macro_rules! semantic {
    ($($(#[doc = $doc:literal])+ $role:ident,)+) => {
        /// The role of a color in a palette.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum Semantic {
            $($(#[doc = $doc])+ $role,)+
        }

        impl Semantic {
            /// Every role in declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$role),+];
        }
    };
}

semantic! {
    /// The main background.
    Surface,
    /// A surface above the main background.
    SurfaceRaised,
    /// Outlines and dividers.
    Border,
    /// Emphasized text.
    TextStrong,
    /// Ordinary text.
    Text,
    /// Secondary text.
    TextMuted,
    /// The accent color for a selection or action.
    Accent,
    /// Text on an accent background.
    OnAccent,
    /// A successful outcome.
    Success,
    /// A condition that needs attention.
    Warning,
    /// An error or danger.
    Danger,
    /// The first chart series.
    Series1,
    /// The second chart series.
    Series2,
    /// The third chart series.
    Series3,
    /// The fourth chart series.
    Series4,
    /// The fifth chart series.
    Series5,
    /// The sixth chart series.
    Series6,
}

/// A color used to draw a part of a control. Declare it with [`theme_key!`](crate::theme_key).
#[derive(Debug)]
pub struct ColorKey {
    name: &'static str,
    fallback: Semantic,
    doc: &'static str,
    module: &'static str,
}

impl ColorKey {
    #[doc(hidden)]
    pub const fn new(
        name: &'static str,
        fallback: Semantic,
        doc: &'static str,
        module: &'static str,
    ) -> Self {
        assert!(!is_blank(name), "a color key needs a name");
        assert!(!is_blank(doc), "a color key needs documentation");
        Self {
            name,
            fallback,
            doc,
            module,
        }
    }

    /// The spelling used in XAML.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The palette role used when the key has no override.
    pub fn fallback(&self) -> Semantic {
        self.fallback
    }

    /// The declaration's documentation line without surrounding whitespace.
    pub fn doc(&self) -> &'static str {
        self.doc.trim()
    }

    /// The Rust module that declared the key.
    pub fn module(&self) -> &'static str {
        self.module
    }
}

/// Declares one or more color keys and registers each in [`color_keys`].
/// Give each key one line of documentation.
///
/// Two mistakes still compile: a name that another key uses, and a prefix that a control listing
/// the key may not use (see [`key_prefix`](crate::key_prefix)). To find them, assert in a test of
/// your crate that [`registration_problems`](crate::registration_problems) returns an empty list.
///
/// ```
/// use doodle_core::{Semantic, theme_key};
/// theme_key! {
///     /// The needle of the gauge.
///     pub GAUGE_NEEDLE: "GaugeNeedle" => Semantic::TextStrong,
/// }
/// ```
///
/// ```compile_fail
/// use doodle_core::{Semantic, theme_key};
/// theme_key! {
///     pub GAUGE_NEEDLE: "GaugeNeedle" => Semantic::TextStrong,
/// }
/// ```
///
/// A key needs a name.
///
/// ```
/// use doodle_core::{Semantic, theme_key};
/// theme_key! {
///     /// The track behind the needle.
///     pub GAUGE_TRACK: "GaugeTrack" => Semantic::Border,
/// }
/// ```
///
/// ```compile_fail
/// use doodle_core::{Semantic, theme_key};
/// theme_key! {
///     /// The track behind the needle.
///     pub GAUGE_TRACK: "  " => Semantic::Border,
/// }
/// ```
///
/// A blank doc line also fails.
///
/// ```compile_fail
/// use doodle_core::{Semantic, theme_key};
/// theme_key! {
///     #[doc = "\u{a0}"]
///     pub GAUGE_TRACK: "GaugeTrack" => Semantic::Border,
/// }
/// ```
#[macro_export]
macro_rules! theme_key {
    ($(#[doc = $doc:literal] $vis:vis $id:ident: $name:literal => $fallback:expr),+ $(,)?) => {
        $(
            #[doc = $doc]
            $vis static $id: $crate::ColorKey =
                $crate::ColorKey::new($name, $fallback, $doc, ::core::module_path!());
            const _: () = {
                #[$crate::__private::linkme::distributed_slice($crate::__private::COLOR_KEYS)]
                #[linkme(crate = $crate::__private::linkme)]
                static __DOODLE_COLOR_KEY: &$crate::ColorKey = &$id;
            };
        )+
    };
}

/// The keys collected from linked crates.
#[linkme::distributed_slice]
#[linkme(crate = linkme)]
pub static COLOR_KEYS: [&'static ColorKey];

/// All linked color keys in name and module order, including duplicates.
pub fn color_keys() -> Vec<&'static ColorKey> {
    sorted_keys(&COLOR_KEYS)
}

fn sorted_keys(keys: &[&'static ColorKey]) -> Vec<&'static ColorKey> {
    let mut keys = keys.to_vec();
    keys.sort_unstable_by_key(|key| (key.name(), key.module()));
    keys
}

/// Matches `text.trim().is_empty()` in static declarations, where `trim` is unavailable.
pub(crate) const fn is_blank(text: &str) -> bool {
    let mut bytes = text.as_bytes();
    while !bytes.is_empty() {
        bytes = match bytes {
            [b'\t'..=b'\r' | b' ', rest @ ..]
            | [0xc2, 0x85 | 0xa0, rest @ ..]
            | [0xe1, 0x9a, 0x80, rest @ ..]
            | [0xe2, 0x80, 0x80..=0x8a | 0xa8 | 0xa9 | 0xaf, rest @ ..]
            | [0xe2, 0x81, 0x9f, rest @ ..]
            | [0xe3, 0x80, 0x80, rest @ ..] => rest,
            _ => return false,
        };
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    static FIRST: ColorKey = ColorKey::new("GaugeTrack", Semantic::Border, "Track.", "a::dial");
    static LAST: ColorKey = ColorKey::new("GaugeTrack", Semantic::Border, "Track.", "z::dial");

    #[test]
    fn blank_text_matches_trim_for_every_character() {
        for c in char::MIN..=char::MAX {
            let mut bytes = [0; 4];
            let text = c.encode_utf8(&mut bytes);
            assert_eq!(is_blank(text), text.trim().is_empty(), "{c:?}");
        }
        assert!(is_blank(""));
        assert!(is_blank("\t\u{b}\u{a0}\u{2003}\n"));
        assert!(!is_blank("\u{a0}a\t"));
    }

    #[test]
    fn duplicate_names_are_kept_in_module_order() {
        for entries in [[&FIRST, &LAST], [&LAST, &FIRST]] {
            let modules: Vec<_> = sorted_keys(&entries)
                .into_iter()
                .map(ColorKey::module)
                .collect();
            assert_eq!(modules, ["a::dial", "z::dial"]);
        }
    }
}
