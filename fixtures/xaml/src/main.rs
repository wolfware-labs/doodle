use artic::UiTree;
use artic::core::tree::TreeKind;
use doodle::controls::ProbeLamp;
use doodle::theme::ProbeTile;

mod probes {
    include!(concat!(env!("OUT_DIR"), "/views/src/views/probes.rs"));
}

fn main() {
    let mut tree = UiTree::new();
    let view = probes::build(&mut tree);
    let lamp = view.lamp.id();
    let tile = view.tile.id();
    assert_ne!(lamp, tile);
    assert!(tree.get_as::<ProbeLamp>(lamp).is_some());
    assert!(tree.get_as::<ProbeTile>(tile).is_some());
    let children = tree.children(TreeKind::Visual, view.root.id());
    assert_eq!(children.collect::<Vec<_>>(), [lamp, tile]);
}

#[test]
fn one_prefix_builds_both_controls() {
    main();
}
