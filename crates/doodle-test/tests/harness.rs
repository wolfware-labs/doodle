#[path = "support/swatch.rs"]
mod swatch;

use accesskit::{Node, NodeId, Rect, Role, TreeId, TreeUpdate};
use artic_core::tree::UiTree;
use artic_element::testing::TemplateHost;
use artic_render::{PhysicalSize, RenderError, Renderer, Scene, SurfaceView, TargetKind};
use artic_vello::testing::with_renderer;
use doodle_test::{Matrix, describe, looks};
use std::cell::Cell;
use swatch::Swatch;

fn node(update: &TreeUpdate, id: NodeId) -> &Node {
    &update
        .nodes
        .iter()
        .find(|(sent, _)| *sent == id)
        .expect("the update includes the referenced node")
        .1
}

fn root(update: &TreeUpdate) -> &Node {
    let id = update.tree.as_ref().expect("a full tree update").root;
    assert_eq!(update.tree_id, TreeId::ROOT);
    assert_eq!(update.focus, id);
    node(update, id)
}

#[test]
fn describe_returns_the_visible_children_in_visual_order() {
    let update = describe(PhysicalSize::new(120, 40), Swatch::with_children);
    let group = root(&update);
    assert_eq!(update.nodes.len(), 3);
    assert_eq!(group.role(), Role::Group);
    assert_eq!(group.label(), Some("Readings"));
    assert_eq!(group.value(), None);
    assert_eq!(group.numeric_value(), None);
    assert_eq!(group.min_numeric_value(), None);
    assert_eq!(group.max_numeric_value(), None);
    assert!(!group.is_disabled());

    let children = group.children();
    assert_eq!(children.len(), 2);
    let pressure = node(&update, children[0]);
    assert_eq!(pressure.role(), Role::Meter);
    assert_eq!(pressure.label(), Some("Pressure"));
    assert_eq!(pressure.value(), Some("7 bar"));
    assert_eq!(pressure.min_numeric_value(), Some(0.0));
    assert_eq!(pressure.numeric_value(), Some(7.0));
    assert_eq!(pressure.max_numeric_value(), Some(10.0));
    assert!(!pressure.is_disabled());
    assert!(pressure.children().is_empty());

    let level = node(&update, children[1]);
    assert_eq!(level.role(), Role::Meter);
    assert_eq!(level.label(), Some("Level"));
    assert_eq!(level.value(), Some("25%"));
    assert_eq!(level.min_numeric_value(), Some(0.0));
    assert_eq!(level.numeric_value(), Some(25.0));
    assert_eq!(level.max_numeric_value(), Some(100.0));
    assert!(level.is_disabled());
    assert!(level.children().is_empty());
}

#[test]
fn describe_accepts_a_node_id_even_without_children_or_pixels() {
    for (width, height) in [(80, 30), (0, 30), (80, 0), (0, 0)] {
        let size = PhysicalSize::new(width, height);
        let update = describe(size, |tree| Swatch::build(tree).id());
        let group = root(&update);
        assert_eq!(update.nodes.len(), 1);
        assert_eq!(group.role(), Role::Group);
        assert_eq!(group.label(), Some("Readings"));
        assert!(group.children().is_empty());
        assert_eq!(
            group.bounds(),
            Some(Rect::new(0.0, 0.0, f64::from(width), f64::from(height)))
        );
    }
}

#[test]
fn describe_applies_the_template_before_layout() {
    let host = TemplateHost::new(|tree| Swatch::build(tree).id());
    let update = describe(PhysicalSize::new(92, 37), |tree: &mut UiTree| {
        let _unrelated = Swatch::build(tree);
        tree.alloc_typed(host)
    });
    let container = root(&update);
    assert_eq!(update.nodes.len(), 2);
    assert_eq!(container.role(), Role::GenericContainer);
    assert_eq!(container.children().len(), 1);
    let child = node(&update, container.children()[0]);
    assert_eq!(child.role(), Role::Group);
    assert_eq!(child.label(), Some("Readings"));
    assert_eq!(child.bounds(), Some(Rect::new(0.0, 0.0, 92.0, 37.0)));
}

#[test]
fn swatch_golden() {
    if let Err(reason) = with_renderer(|renderer| {
        looks(
            renderer,
            "swatch",
            PhysicalSize::new(32, 24),
            Matrix::One,
            Swatch::build,
            |stem| artic_test::golden!(stem),
        )
        .unwrap_or_else(|error| panic!("{error}"));
    }) {
        artic_test::require::no_gpu(reason);
    }
}

struct NoPixels;

impl Renderer for NoPixels {
    fn accepts(&self, _kind: TargetKind) -> bool {
        false
    }

    fn render(&mut self, _scene: &Scene, view: SurfaceView<'_>) -> Result<(), RenderError> {
        Err(RenderError::Unsupported(view.target.kind()))
    }
}

#[test]
fn empty_surfaces_build_a_tree_without_rendering_or_opening_an_image() {
    for (width, height) in [(0, 1), (1, 0), (0, 0)] {
        let built = Cell::new(0);
        looks(
            &mut NoPixels,
            "empty",
            PhysicalSize::new(width, height),
            Matrix::Full,
            |tree| {
                built.set(built.get() + 1);
                Swatch::build(tree).id()
            },
            |_| panic!("a zero area has no golden"),
        )
        .unwrap();
        assert_eq!(built.get(), 1);
    }
}

#[test]
fn renderer_failure_names_the_image_and_fails_the_test() {
    let error = looks(
        &mut NoPixels,
        "unrenderable",
        PhysicalSize::new(1, 1),
        Matrix::One,
        Swatch::build,
        |_| panic!("no image was rendered"),
    )
    .unwrap_err();
    assert!(error.contains("unrenderable"), "{error}");
}
