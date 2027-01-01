//! Test helpers for Doodle control crates.
//!
//! Keep accessibility assertions in a test that can run without a renderer.
//! Pass the same builder to the image test so both checks see the same control.
//!
//! ```no_run
//! use artic_core::tree::{NodeId, UiTree};
//! use artic_render::{PhysicalSize, Renderer};
//! use doodle_test::{Matrix, describe, looks};
//!
//! const SIZE: PhysicalSize = PhysicalSize::new(120, 40);
//!
//! fn check_label(build: fn(&mut UiTree) -> NodeId) {
//!     let update = describe(SIZE, build);
//!     assert!(update.nodes.iter().any(|(_, node)| node.label() == Some("Pressure")));
//! }
//!
//! fn check_image(renderer: &mut impl Renderer, build: fn(&mut UiTree) -> NodeId)
//!     -> Result<(), String>
//! {
//!     looks(renderer, "pressure", SIZE, Matrix::Full, build, |stem| {
//!         artic_test::golden!(stem)
//!     })
//! }
//! ```

use accesskit::TreeUpdate;
use artic_core::dispatcher::Dispatcher;
use artic_core::error::Chain;
use artic_core::reactive::{Scope, flush_effects};
use artic_core::tree::{NodeId, UiTree};
use artic_element::{ElementTypes, TemplateLimits, apply_templates};
use artic_platform::{
    Accessibility, Axes, Clock, DisplayId, Frame, FrameServices, Pipeline, SurfaceInfo,
};
use artic_render::{PhysicalSize, Renderer, SurfaceId};
use artic_test::golden::{self, Golden, GoldenError};
use std::mem::take;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::thread::panicking;

pub mod bench;

/// Which visual settings to compare for a control.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Matrix {
    /// All supported settings. Currently only the unnamed default is available.
    Full,
    /// The default setting alone, for cases independent of visual settings.
    One,
}

/// Builds and draws a fresh tree for each setting and checks its image.
///
/// Pass `|stem| artic_test::golden!(stem)` to keep images in the calling crate.
/// Choose a unique image name per test in the crate so a passing test cannot
/// remove another test's failure images.
/// A zero width or height still exercises layout without drawing any pixels.
/// A task that always queues itself again keeps this from returning, as it would
/// freeze an app.
///
/// # Errors
///
/// Reports all settings that failed to prepare, render or match their golden.
/// A panic during building or preparation counts as a failure of that setting.
/// Fix that panic first. The tasks it leaves behind belong to the thread and can
/// run during the next setting, causing further failures.
///
/// # Panics
///
/// A panic while drawing ends the run.
pub fn looks<N: Into<NodeId>>(
    renderer: &mut impl Renderer,
    name: &str,
    size: PhysicalSize,
    matrix: Matrix,
    build: impl Fn(&mut UiTree) -> N,
    at: impl Fn(&str) -> Golden,
) -> Result<(), String> {
    let settings = match matrix {
        Matrix::Full | Matrix::One => &[""],
    };
    run_settings(renderer, name, size, settings, build, at)
}

fn run_settings<N: Into<NodeId>>(
    renderer: &mut impl Renderer,
    name: &str,
    size: PhysicalSize,
    settings: &[&str],
    build: impl Fn(&mut UiTree) -> N,
    at: impl Fn(&str) -> Golden,
) -> Result<(), String> {
    let mut missing = 0;
    let mut check = |stem: &str| {
        // Each setting gets a fresh tree, text engine and pipeline. Drawing shares the renderer.
        let (frame, _) =
            catch_unwind(AssertUnwindSafe(|| prepare(size, &build))).map_err(|panic| {
                let message = panic
                    .downcast_ref::<&str>()
                    .copied()
                    .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
                    .unwrap_or("no message");
                format!("preparation panicked: {message}")
            })??;
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let image = golden::render(renderer, frame.scene(), size, 1.0)
            .map_err(|error| Chain(&error).to_string())?;
        at(stem).check(&image).map_err(|error| match error {
            GoldenError::Missing { golden } => {
                missing += 1;
                format!("no golden at {}", golden.display())
            }
            _ => Chain(&error).to_string(),
        })
    };

    let mut failures = Vec::new();
    for setting in settings {
        let stem = if setting.is_empty() {
            name.to_owned()
        } else {
            format!("{name}.{setting}")
        };
        if let Err(error) = check(&stem) {
            failures.push(format!("{stem}: {error}"));
        }
    }
    if failures.is_empty() {
        return Ok(());
    }
    if missing == failures.len() {
        let thread = std::thread::current();
        let test = thread.name().unwrap_or("<test-name>");
        // Cargo sets this to the package of the running test.
        let package = std::env::var("CARGO_PKG_NAME").unwrap_or_else(|_| "<package>".into());
        failures.push(format!(
            "To record, run the command below. If another test target of the package has a test with this name, add --test <target> or --lib after the package.\n\
             ARTIC_UPDATE_GOLDENS=1 cargo test --locked -p {package} -- {test} --exact"
        ));
    } else if missing > 0 {
        failures.push("Resolve the other failures before recording missing images. Recording rewrites every image in this test.".into());
    }
    Err(failures.join("\n"))
}

/// Builds and lays out a control and returns its complete accessibility tree.
/// The builder can return a typed handle or a node ID. No GPU is required.
///
/// Tasks that layout or drawing queues run before this returns. The tree it
/// returns does not show what they change. A task that always queues itself again
/// keeps this from returning, as it would freeze an app.
///
/// # Panics
///
/// Panics if the root is not a registered element or the first update omits it.
#[track_caller]
pub fn describe<N: Into<NodeId>>(
    size: PhysicalSize,
    build: impl FnOnce(&mut UiTree) -> N,
) -> TreeUpdate {
    match prepare(size, build) {
        Ok((_, update)) => update,
        Err(error) => panic!("{error}"),
    }
}

/// A tree and the scope that owns what its builder creates outside the tree, such as an effect.
/// A node may still read a signal of the scope, so the tree goes first. The order of the fields
/// keeps that true when queued work panics.
#[derive(Default)]
struct Built {
    tree: UiTree,
    scope: BuildScope,
}

impl Built {
    fn build<N: Into<NodeId>>(&mut self, build: impl FnOnce(&mut UiTree) -> N) -> NodeId {
        self.scope.0.run(|| build(&mut self.tree).into())
    }

    fn settle(&mut self, types: &ElementTypes, root: NodeId) {
        self.scope.0.run(|| settle(&mut self.tree, types, root));
    }
}

/// What ends may still queue work, and queued work may still use what ends after it. So the queue
/// runs empty before the tree drops, before the scope ends and after it.
impl Drop for Built {
    fn drop(&mut self) {
        self.scope.0.run(|| {
            finish();
            drop(take(&mut self.tree));
            finish();
        });
    }
}

struct BuildScope(Scope);

impl Default for BuildScope {
    fn default() -> Self {
        Self(Scope::new_root())
    }
}

impl Drop for BuildScope {
    fn drop(&mut self) {
        self.0.dispose_if_reachable();
        finish();
    }
}

/// Runs the work a control left in the queue, unless its thread is panicking.
fn finish() {
    if !panicking() {
        drain();
    }
}

fn mount<N: Into<NodeId>>(
    build: impl FnOnce(&mut UiTree) -> N,
) -> Result<(Built, ElementTypes, NodeId), String> {
    let mut built = Built::default();
    let root = built.build(build);
    let types = ElementTypes::from_link_time();
    if built
        .tree
        .get(root)
        .and_then(|object| types.element(object))
        .is_none()
    {
        return Err(format!(
            "root {root:?} is not a registered element in this tree"
        ));
    }
    built.settle(&types, root);
    Ok((built, types, root))
}

/// Does the work that waits for a frame, in the order of Artic's runner: it drains pending work
/// on both sides of the template pass.
fn settle(tree: &mut UiTree, types: &ElementTypes, root: NodeId) {
    drain();
    apply_templates(tree, types, root, TemplateLimits::default());
    drain();
}

fn drain() {
    loop {
        Dispatcher::run_pending();
        flush_effects();
        if Dispatcher::is_idle() {
            break;
        }
    }
}

fn prepare<N: Into<NodeId>>(
    size: PhysicalSize,
    build: impl FnOnce(&mut UiTree) -> N,
) -> Result<(Frame, TreeUpdate), String> {
    let (mut built, types, root) = mount(build)?;
    let mut text = artic_test::text::engine();
    let clock = Clock::frozen();
    let mut capture = Capture(None);
    let mut services = FrameServices::new(&types, &mut text, &clock);
    services.accessibility = Some(&mut capture);
    let frame = draw_frame(
        &mut Pipeline::new(),
        &mut built.tree,
        root,
        size,
        &mut services,
    );
    Ok((frame, capture.finish(root)?))
}

/// Lays out and records one frame. Images and benchmarks share it, so they draw the same control.
fn draw_frame(
    pipeline: &mut Pipeline,
    tree: &mut UiTree,
    root: NodeId,
    size: PhysicalSize,
    services: &mut FrameServices<'_>,
) -> Frame {
    let info = SurfaceInfo {
        size,
        scale: 1.0,
        display: DisplayId::new(1),
        refresh_rate: None,
    };
    pipeline.prepare(tree, root, SurfaceId::new(1), &info, services, Axes::NONE)
}

struct Capture(Option<TreeUpdate>);

impl Accessibility for Capture {
    fn is_active(&self, _surface: SurfaceId) -> bool {
        true
    }

    fn update(&mut self, _surface: SurfaceId, update: TreeUpdate) {
        self.0 = Some(update);
    }
}

impl Capture {
    fn finish(self, root: NodeId) -> Result<TreeUpdate, String> {
        let id = accesskit::NodeId(root.to_bits());
        self.0
            .filter(|update| {
                update.tree.as_ref().is_some_and(|tree| tree.root == id)
                    && update.nodes.iter().any(|(sent, _)| *sent == id)
            })
            .ok_or_else(|| format!("missing full accessibility update for root {root:?}"))
    }
}

#[cfg(test)]
mod bench_tests;

#[cfg(test)]
mod matrix_tests;

#[cfg(test)]
#[path = "../tests/support/swatch.rs"]
mod swatch;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::swatch::Swatch;
    use artic_core::Object;
    use artic_core::property::{Affects, Inheritance, Property, PropertyKey, PropertyVisitor};
    use artic_core::reactive::{Signal, effect, live_counts};
    use artic_element::{AccessCx, Element, RenderCx};
    use artic_layout::{ArrangeCx, Layoutable, MeasureCx, Rect, Size};
    use artic_render::SceneBuilder;
    use artic_render::testing::FirstColor;
    use artic_test::golden::{Image, render};
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    #[test]
    fn prepare_arranges_and_paints_the_swatch() {
        let size = PhysicalSize::new(3, 2);
        let (frame, update) = prepare(size, Swatch::with_children).unwrap();
        let image = render(&mut FirstColor, frame.scene(), size, 1.0).unwrap();
        assert_eq!(image, Image::new(3, 2, vec![[255, 0, 0, 255]; 6]));
        assert_eq!(update.nodes.len(), 3);
        assert_eq!(
            update
                .nodes
                .iter()
                .find(|(id, _)| *id == update.focus)
                .unwrap()
                .1
                .bounds(),
            Some(accesskit::Rect::new(0.0, 0.0, 3.0, 2.0)),
        );
    }

    #[test]
    fn what_a_builder_creates_ends_with_its_tree() {
        let before = live_counts();
        describe(PhysicalSize::new(3, 2), |tree| {
            let reading = Signal::new(0);
            let follow = move || {
                effect(move || {
                    reading.get();
                });
            };
            follow();
            Dispatcher::post_local(follow);
            Swatch::with_children(tree)
        });
        assert_eq!(live_counts(), before);
    }

    /// Reads a signal of its builder when the tree drops it.
    #[derive(Debug)]
    struct LastReading(Signal<u8>, Rc<Cell<u8>>);

    impl Object for LastReading {
        fn visit_properties(&self, _visitor: &mut PropertyVisitor<'_>) {}
    }

    impl Drop for LastReading {
        fn drop(&mut self) {
            self.1.set(self.0.get());
        }
    }

    #[test]
    fn a_tree_goes_before_its_scope_when_queued_work_panics() {
        let before = live_counts();
        let last = Rc::new(Cell::new(0));
        let mut built = Built::default();
        built.build(|tree| tree.alloc_typed(LastReading(Signal::new(7), Rc::clone(&last))));
        Dispatcher::post_local(|| panic!("late"));
        let panic = catch_unwind(AssertUnwindSafe(|| drop(built))).unwrap_err();
        assert_eq!(panic.downcast_ref(), Some(&"late"));
        assert_eq!(last.get(), 7);
        assert_eq!(live_counts(), before);
    }

    /// When a control queues work.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Moment {
        Measure,
        Arrange,
        Render,
        Describe,
        TreeDrop,
        ScopeDrop,
    }

    /// Queues a task at each moment. All but the last change a property of their control or read
    /// a signal of its builder, and create an effect.
    #[derive(Debug)]
    struct Poster {
        level: Property<u8>,
        reading: Signal<u8>,
        ran: Rc<RefCell<Vec<Moment>>>,
    }

    static LEVEL: PropertyKey<u8> = PropertyKey::new("Level", Affects::RENDER, Inheritance::None);

    impl Poster {
        fn alloc(tree: &mut UiTree, ran: &Rc<RefCell<Vec<Moment>>>) -> NodeId {
            Signal::new(ScopeValue(Rc::clone(ran)));
            tree.alloc_typed(Self {
                level: Property::new(&LEVEL, 0),
                reading: Signal::new(0),
                ran: Rc::clone(ran),
            })
            .id()
        }

        fn post(&self, moment: Moment) {
            let (level, reading, ran) = (self.level, self.reading, Rc::clone(&self.ran));
            Dispatcher::post_local(move || {
                if moment != Moment::TreeDrop {
                    level.set(level.get().wrapping_add(1));
                }
                effect(move || {
                    reading.get();
                });
                ran.borrow_mut().push(moment);
            });
        }
    }

    impl Drop for Poster {
        fn drop(&mut self) {
            self.post(Moment::TreeDrop);
        }
    }

    /// A value of a signal that queues a task when its scope ends.
    struct ScopeValue(Rc<RefCell<Vec<Moment>>>);

    impl Drop for ScopeValue {
        fn drop(&mut self) {
            let ran = Rc::clone(&self.0);
            Dispatcher::post_local(move || ran.borrow_mut().push(Moment::ScopeDrop));
        }
    }

    impl Object for Poster {
        fn visit_properties(&self, visitor: &mut PropertyVisitor<'_>) {
            visitor.visit(&self.level);
        }
    }

    impl Layoutable for Poster {
        fn measure(&self, _cx: &mut MeasureCx<'_>, available: Size) -> Size {
            self.post(Moment::Measure);
            available
        }

        fn arrange(&self, _cx: &mut ArrangeCx<'_>, _rect: Rect) {
            self.post(Moment::Arrange);
        }
    }

    impl Element for Poster {
        fn render(&self, _cx: &mut RenderCx<'_>, _scene: &mut SceneBuilder) {
            self.post(Moment::Render);
        }

        fn accessibility(&self, cx: &AccessCx<'_>) -> accesskit::Node {
            self.post(Moment::Describe);
            cx.container()
        }
    }

    artic_element::element_type!(Poster);

    #[test]
    fn a_control_finishes_its_queued_work_before_it_ends() {
        let ran = Rc::default();
        let before = live_counts();
        describe(PhysicalSize::new(3, 2), |tree| Poster::alloc(tree, &ran));
        assert_eq!(
            *ran.borrow(),
            [
                Moment::Measure,
                Moment::Arrange,
                Moment::Describe,
                Moment::Render,
                Moment::TreeDrop,
                Moment::ScopeDrop,
            ],
        );
        assert!(Dispatcher::is_idle());
        assert_eq!(live_counts(), before);
    }

    #[test]
    fn a_control_that_panics_does_not_run_its_queued_work() {
        let ran = Rc::new(Cell::new(false));
        let task = Rc::clone(&ran);
        let panic = catch_unwind(AssertUnwindSafe(|| {
            describe(PhysicalSize::new(3, 2), |_| -> NodeId {
                Dispatcher::post_local(move || task.set(true));
                panic!("broken control");
            });
        }))
        .unwrap_err();
        assert_eq!(panic.downcast_ref(), Some(&"broken control"));
        assert!(!ran.get());
    }

    #[derive(Debug)]
    struct Unregistered;

    impl Object for Unregistered {
        fn visit_properties(&self, _visitor: &mut PropertyVisitor<'_>) {}
    }

    #[test]
    fn rejects_an_unregistered_root() {
        let error = prepare(PhysicalSize::new(1, 1), |tree| {
            tree.alloc_typed(Unregistered)
        })
        .unwrap_err();
        assert!(error.contains("registered"), "{error}");
    }

    #[test]
    #[should_panic(expected = "is not a registered element in this tree")]
    fn describe_panics_on_an_unregistered_root() {
        describe(PhysicalSize::new(1, 1), |tree| {
            tree.alloc_typed(Unregistered)
        });
    }

    #[test]
    fn looks_names_each_setting_that_cannot_be_prepared() {
        let error = run_settings(
            &mut FirstColor,
            "bad",
            PhysicalSize::new(1, 1),
            &["one", "two"],
            |tree| tree.alloc_typed(Unregistered),
            |_| panic!("an unregistered root cannot produce an image"),
        )
        .unwrap_err();
        assert!(error.contains("bad.one: root"), "{error}");
        assert!(error.contains("bad.two: root"), "{error}");
    }

    #[test]
    fn requires_a_full_update_with_the_built_root() {
        let mut tree = UiTree::new();
        let root = Swatch::build(&mut tree).id();
        let id = accesskit::NodeId(root.to_bits());
        let mut update = TreeUpdate {
            nodes: Vec::new(),
            tree: Some(accesskit::TreeInfo::new(id)),
            tree_id: accesskit::TreeId::ROOT,
            focus: id,
        };
        assert!(Capture(None).finish(root).is_err());
        assert!(Capture(Some(update.clone())).finish(root).is_err());
        update
            .nodes
            .push((id, accesskit::Node::new(accesskit::Role::Group)));
        let other = Swatch::build(&mut tree).id();
        assert!(Capture(Some(update.clone())).finish(other).is_err());
        update.tree = Some(accesskit::TreeInfo::new(accesskit::NodeId(other.to_bits())));
        assert!(Capture(Some(update.clone())).finish(root).is_err());
        update.tree = None;
        assert!(Capture(Some(update)).finish(root).is_err());
    }

    #[test]
    fn crate_names() {
        assert_eq!(env!("CARGO_PKG_NAME"), "doodle-test");
        assert_eq!(env!("CARGO_CRATE_NAME"), "doodle_test");
    }
}
