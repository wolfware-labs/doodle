//! Times how long a control takes to build, lay out, draw and update.
//!
//! [`control`] adds six Criterion benchmarks for one control, always under the same names, so
//! results compare between controls. Only `update_accessible` includes the work for a screen
//! reader. GPU work is not timed.
//!
//! ```no_run
//! use artic_core::tree::{NodeId, UiTree};
//! use artic_render::PhysicalSize;
//! use criterion::Criterion;
//!
//! fn gauge(c: &mut Criterion, build: fn(&mut UiTree) -> NodeId) {
//!     doodle_test::bench::control(
//!         c,
//!         "gauge",
//!         PhysicalSize::new(120, 120),
//!         5, // the gauge and its four labels
//!         build,
//!         &[3.0, 7.0],
//!         |tree, gauge, value| set_value(tree, gauge, *value),
//!     );
//! }
//! # fn set_value(_: &mut UiTree, _: NodeId, _: f64) {}
//! ```

use crate::{Built, Capture, draw_frame, mount, settle};
use artic_core::reactive::live_counts;
use artic_core::time::Clock;
use artic_core::tree::{NodeId, TreeKind, UiTree};
use artic_element::ElementTypes;
use artic_layout::text::TextEngine;
use artic_layout::{LayoutManager, LayoutStats, PixelGrid, Size};
use artic_platform::{Frame, FrameServices, Pipeline};
use artic_render::{Command, Compositor, PhysicalSize, Scene, SceneItem};
use criterion::measurement::Measurement;
use criterion::{BatchSize, BenchmarkGroup, Criterion};
use std::iter::once;

/// Times one control in six benchmarks.
///
/// | Benchmark | What is timed |
/// | --- | --- |
/// | `<name>/build` | `build`, then waiting tasks and effects and the template pass |
/// | `<name>/layout_cold` | The first measure and arrange of a new control |
/// | `<name>/layout_again` | Marking every element as changed, then laying out again |
/// | `<name>/draw` | Recording the whole scene |
/// | `<name>/update` | Setting the next value, then one frame without a screen reader |
/// | `<name>/update_accessible` | The same with a screen reader connected |
///
/// `build` also times adding each new property to a scope, as Artic does for a template. A frame is
/// waiting tasks and effects, the template pass, layout and drawing. Dropping it is timed too.
/// Tasks that layout or drawing queues are not timed in the layout and draw benchmarks. A timed
/// frame runs those of the frame before it. A task that always queues itself again keeps this from
/// returning, as it would freeze an app.
///
/// Only one control is alive at a time. The one that was checked is timed first and then ends.
/// `build` and `layout_cold` come last, with a new control for each iteration.
///
/// `elements` is how many elements layout places, the root and its template parts included.
/// Collapsed elements do not count.
///
/// `set` puts one of `values` into the control. The harness goes through the values in order and
/// starts again after the last, on one tree and across the benchmarks. `layout_again` and `draw`
/// time the control with the first value. Each step has to cause work, and a value has to draw the
/// same every time it follows the same value. A result is the mean over the steps, so choose
/// values that cost about the same.
///
/// `set` must reach the control only through the tree and the root it is given. It must also free
/// what it creates, because it runs thousands of times. Only signals, memos, effects and scopes are
/// checked.
///
/// Fonts and shaping plans stay cached between iterations, in `layout_cold` too. The text itself is
/// shaped again whenever it is measured.
///
/// # Panics
///
/// Panics before timing anything if the root is not a registered element, layout does not place
/// it, layout places another number of elements than `elements`, the control draws nothing, there
/// are fewer than two values, a step causes no work, a value draws differently the second time,
/// or `set` leaves signals or effects behind.
#[track_caller]
pub fn control<N: Into<NodeId>, V, M: Measurement>(
    c: &mut Criterion<M>,
    name: &str,
    size: PhysicalSize,
    elements: usize,
    build: impl Fn(&mut UiTree) -> N,
    values: &[V],
    set: impl Fn(&mut UiTree, NodeId, &V),
) {
    let mut changes = Changes {
        values,
        set,
        next: 0,
    };
    let checked = Mounted::new(size, &build).and_then(|mut control| {
        control.check(elements, &mut changes)?;
        Ok(control)
    });
    let control = match checked {
        Ok(control) => control,
        Err(error) => panic!("{name}: {error}"),
    };
    let mut group = c.benchmark_group(name);
    time_checked(&mut group, control, &mut changes);
    time_new(&mut group, size, &build);
    group.finish();
}

/// Times the control that was checked. It ends here, because its queued work could otherwise run
/// in a control that is built later.
fn time_checked<V, M: Measurement>(
    group: &mut BenchmarkGroup<'_, M>,
    mut control: Mounted,
    changes: &mut Changes<'_, V, impl Fn(&mut UiTree, NodeId, &V)>,
) {
    group.bench_function("layout_again", |b| {
        let nodes = control.nodes();
        let mut layout = LayoutManager::default();
        control.lay_out(&mut layout);
        b.iter(|| {
            for &node in &nodes {
                LayoutManager::invalidate_measure(&mut control.built.tree, node);
            }
            control.lay_out(&mut layout)
        });
    });
    group.bench_function("draw", |b| {
        b.iter_batched_ref(
            Compositor::default,
            |compositor| control.record(compositor),
            BatchSize::LargeInput,
        );
    });
    group.bench_function("update", |b| {
        b.iter(|| {
            changes.apply(&mut control.built.tree, control.root);
            control.frame(None)
        });
    });
    group.bench_function("update_accessible", |b| {
        // Each sample starts from a full description, because a frame without a screen reader
        // clears the marks that tell what to describe again.
        let mut reader = Capture(None);
        control.pipeline.request_full_accessibility();
        control.frame(Some(&mut reader));
        reader
            .finish(control.root)
            .expect("a full accessibility tree");
        let mut reader = Capture(None);
        b.iter(|| {
            changes.apply(&mut control.built.tree, control.root);
            control.frame(Some(&mut reader))
        });
    });
}

/// Times a new control in each iteration. Each one ends before the next is built, for the same
/// reason.
fn time_new<N: Into<NodeId>, M: Measurement>(
    group: &mut BenchmarkGroup<'_, M>,
    size: PhysicalSize,
    build: &impl Fn(&mut UiTree) -> N,
) {
    let types = ElementTypes::from_link_time();
    let mut text = artic_test::text::engine();
    group.bench_function("build", |b| {
        b.iter_batched_ref(
            Built::default,
            |built| {
                let root = built.build(build);
                built.settle(&types, root);
            },
            BatchSize::PerIteration,
        );
    });
    group.bench_function("layout_cold", |b| {
        b.iter_batched_ref(
            || {
                let mut built = Built::default();
                let root = built.build(build);
                built.settle(&types, root);
                (built, root, LayoutManager::default())
            },
            |(built, root, layout)| {
                lay_out(layout, &mut built.tree, &types, *root, size, &mut text)
            },
            BatchSize::PerIteration,
        );
    });
}

/// The values a benchmark goes through, from the last back to the first.
struct Changes<'a, V, S> {
    values: &'a [V],
    set: S,
    next: usize,
}

impl<V, S: Fn(&mut UiTree, NodeId, &V)> Changes<'_, V, S> {
    fn apply(&mut self, tree: &mut UiTree, root: NodeId) {
        (self.set)(tree, root, &self.values[self.next]);
        self.next = (self.next + 1) % self.values.len();
    }
}

/// A control in its tree, with the pipeline that drew its last frame.
struct Mounted {
    built: Built,
    types: ElementTypes,
    root: NodeId,
    size: PhysicalSize,
    text: Box<dyn TextEngine>,
    pipeline: Pipeline,
}

impl Mounted {
    fn new<N: Into<NodeId>>(
        size: PhysicalSize,
        build: impl FnOnce(&mut UiTree) -> N,
    ) -> Result<Self, String> {
        let (built, types, root) = mount(build)?;
        Ok(Self {
            built,
            types,
            root,
            size,
            text: Box::new(artic_test::text::engine()),
            pipeline: Pipeline::new(),
        })
    }

    /// Draws the control and goes through the values, so no phase times a control that is missing,
    /// empty or still.
    fn check<V>(
        &mut self,
        elements: usize,
        changes: &mut Changes<'_, V, impl Fn(&mut UiTree, NodeId, &V)>,
    ) -> Result<(), String> {
        let frame = self.frame(None);
        self.check_placed(elements)?;
        if !draws(frame.scene()) {
            return Err("the control draws nothing".into());
        }
        self.check_changes(changes)
    }

    /// Goes through the values twice. The second pass shows that a step works the same each time
    /// and leaves nothing behind that would make later steps slower.
    fn check_changes<V>(
        &mut self,
        changes: &mut Changes<'_, V, impl Fn(&mut UiTree, NodeId, &V)>,
    ) -> Result<(), String> {
        let count = changes.values.len();
        if count < 2 {
            return Err(format!("got {count} values, needs at least two"));
        }
        // The first value follows the builder here and the last value from then on, so its first
        // drawing may differ.
        changes.apply(&mut self.built.tree, self.root);
        let mut last = self.frame(None);
        let mut drawn: Vec<Vec<SceneItem>> = Vec::with_capacity(count);
        let mut alive = None;
        for _ in 0..2 {
            for step in 0..count {
                let value = changes.next;
                changes.apply(&mut self.built.tree, self.root);
                let next = self.frame(None);
                let stats = next.stats();
                if stats.measured + stats.arranged == 0 && next.scene() == last.scene() {
                    return Err(format!("setting values[{value}] causes no work"));
                }
                let items = next.scene().items();
                match drawn.get(step) {
                    None => drawn.push(items.to_vec()),
                    Some(before) if draw_the_same(before, items) => {}
                    Some(_) => {
                        return Err(format!("values[{value}] draws differently the second time"));
                    }
                }
                last = next;
            }
            let counts = live_counts();
            if alive.replace(counts).is_some_and(|before| before != counts) {
                return Err("setting the values leaves signals or effects behind".into());
            }
        }
        Ok(())
    }

    fn check_placed(&self, elements: usize) -> Result<(), String> {
        let layout = self.pipeline.nodes(&self.types).layout;
        if layout
            .rect(self.root)
            .is_none_or(|rect| rect.width <= 0.0 || rect.height <= 0.0)
        {
            return Err("layout gives the control no space".into());
        }
        let placed = self
            .nodes()
            .into_iter()
            .filter(|&node| layout.rect(node).is_some())
            .count();
        if placed != elements {
            return Err(format!("elements placed: {placed}, expected {elements}"));
        }
        Ok(())
    }

    fn nodes(&self) -> Vec<NodeId> {
        once(self.root)
            .chain(self.built.tree.descendants(TreeKind::Visual, self.root))
            .collect()
    }

    fn lay_out(&mut self, layout: &mut LayoutManager) -> LayoutStats {
        lay_out(
            layout,
            &mut self.built.tree,
            &self.types,
            self.root,
            self.size,
            &mut *self.text,
        )
    }

    fn record(&mut self, compositor: &mut Compositor) -> Scene {
        compositor.compose(
            &mut self.built.tree,
            self.root,
            &mut self.pipeline.nodes(&self.types),
        )
    }

    fn frame(&mut self, reader: Option<&mut Capture>) -> Frame {
        settle(&mut self.built.tree, &self.types, self.root);
        let clock = Clock::frozen();
        let mut services = FrameServices::new(&self.types, &mut *self.text, &clock);
        services.accessibility = reader.map(|reader| reader as _);
        draw_frame(
            &mut self.pipeline,
            &mut self.built.tree,
            self.root,
            self.size,
            &mut services,
        )
    }
}

fn lay_out(
    layout: &mut LayoutManager,
    tree: &mut UiTree,
    types: &ElementTypes,
    root: NodeId,
    size: PhysicalSize,
    text: &mut dyn TextEngine,
) -> LayoutStats {
    let grid = PixelGrid {
        scale: 1.0,
        snap: true,
    };
    let size = Size::new(size.width as f32, size.height as f32);
    layout.run(tree, types, root, size, grid, text)
}

/// Compares what was drawn. Scenes themselves are only equal when nothing was recorded again.
fn draw_the_same(before: &[SceneItem], after: &[SceneItem]) -> bool {
    before.len() == after.len()
        && before.iter().zip(after).all(|pair| match pair {
            (SceneItem::Fragment(before), SceneItem::Fragment(after)) => {
                before.commands() == after.commands()
            }
            (before, after) => before == after,
        })
}

fn draws(scene: &Scene) -> bool {
    scene.items().iter().any(|item| match item {
        SceneItem::Fragment(fragment) => fragment
            .commands()
            .iter()
            .any(|command| !matches!(command, Command::Push(_) | Command::Pop)),
        _ => false,
    })
}
