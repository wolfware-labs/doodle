//! Theme keys declared by a crate outside Doodle.

use std::collections::HashSet;
use std::ptr;

use doodle_core::{ColorKey, Semantic, color_keys, theme_key};

theme_key! {
    /// The track behind the needle.
    pub GAUGE_TRACK: "GaugeTrack" => Semantic::Border,
    /// The needle of the gauge.
    pub GAUGE_NEEDLE: "GaugeNeedle" => Semantic::TextStrong,
}

#[test]
fn linked_keys_keep_their_identity_and_follow_name_order() {
    let keys = color_keys();
    assert_eq!(keys.len(), 2, "{keys:?}");
    let expected: [(&ColorKey, _, _, _); 2] = [
        (
            &GAUGE_NEEDLE,
            "GaugeNeedle",
            Semantic::TextStrong,
            "The needle of the gauge.",
        ),
        (
            &GAUGE_TRACK,
            "GaugeTrack",
            Semantic::Border,
            "The track behind the needle.",
        ),
    ];
    for (key, (original, name, fallback, doc)) in keys.into_iter().zip(expected) {
        assert!(ptr::eq(key, original), "{name}");
        assert_eq!(key.name(), name);
        assert_eq!(key.fallback(), fallback, "{name}");
        assert_eq!(key.doc(), doc, "{name}");
        assert_eq!(key.module(), module_path!(), "{name}");
    }
}

#[test]
fn every_semantic_color_has_one_slot_in_declaration_order() {
    use Semantic::*;
    let all: &[Semantic] = Semantic::ALL;
    assert_eq!(
        all,
        [
            Surface,
            SurfaceRaised,
            Border,
            TextStrong,
            Text,
            TextMuted,
            Accent,
            OnAccent,
            Success,
            Warning,
            Danger,
            Series1,
            Series2,
            Series3,
            Series4,
            Series5,
            Series6,
        ]
    );
    let unique: HashSet<_> = all.iter().collect();
    assert_eq!(unique.len(), 17);
    for (index, color) in all.iter().enumerate() {
        assert_eq!(*color as usize, index, "{color:?}");
    }
}
