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
//!     let mut turned = false;
//!     // The gauge has five elements: itself and four labels.
//!     doodle_test::bench::control(c, "gauge", PhysicalSize::new(120, 120), 5, build, |tree, gauge| {
//!         turned = !turned;
//!         set_value(tree, gauge, if turned { 7.0 } else { 3.0 });
//!     });
//! }
//! # fn set_value(_: &mut UiTree, _: NodeId, _: f64) {}
//! ```

use crate::{Built, Capture, draw_frame, mount, settle};
use artic_core::time::Clock;
use artic_core::tree::{NodeId, TreeKind, UiTree};
use artic_element::ElementTypes;
use artic_layout::text::TextEngine;
use artic_layout::{LayoutManager, LayoutStats, PixelGrid, Size};
use artic_platform::{Frame, FrameServices, Pipeline};
use artic_render::{Command, Compositor, PhysicalSize, Scene, SceneItem};
use criterion::measurement::Measurement;
use criterion::{BatchSize, Criterion};
use std::iter::once;

/// Times one control in six benchmarks.
///
/// | Benchmark | What is timed |
/// | --- | --- |
/// | `<name>/build` | `build`, then the template pass |
/// | `<name>/layout_cold` | The first measure and arrange |
/// | `<name>/layout_again` | Marking every element as changed, then laying out again |
/// | `<name>/draw` | Recording the whole scene |
/// | `<name>/update` | `change`, then the layout and drawing it causes, without a screen reader |
/// | `<name>/update_accessible` | The same with a screen reader connected |
///
/// `elements` is how many elements layout places, the root and its template parts included.
/// Collapsed elements do not count.
///
/// `change` runs again and again on one tree, so it has to change something every time, for
/// example by switching between two values. Text stays in the shaping caches between iterations.
///
/// # Panics
///
/// Panics before timing anything if the root is not a registered element, layout does not place
/// it, layout places another number of elements than `elements`, the control draws nothing, or
/// one of the first two runs of `change` causes no work.
#[track_caller]
pub fn control<N: Into<NodeId>, M: Measurement>(
    c: &mut Criterion<M>,
    name: &str,
    size: PhysicalSize,
    elements: usize,
    build: impl Fn(&mut UiTree) -> N,
    mut change: impl FnMut(&mut UiTree, NodeId),
) {
    let checked = Mounted::new(size, &build).and_then(|mut control| {
        control.check(elements, &mut change)?;
        Ok(control)
    });
    let mut control = match checked {
        Ok(control) => control,
        Err(error) => panic!("{name}: {error}"),
    };
    let mut group = c.benchmark_group(name);
    group.bench_function("build", |b| {
        b.iter_batched_ref(
            Built::default,
            |built| {
                let root = built.build(&build);
                built.settle(&control.types, root);
            },
            BatchSize::LargeInput,
        );
    });
    group.bench_function("layout_cold", |b| {
        b.iter_batched_ref(
            || {
                let mut built = Built::default();
                let root = built.build(&build);
                built.settle(&control.types, root);
                (built, root, LayoutManager::default())
            },
            |(built, root, layout)| {
                lay_out(
                    layout,
                    &mut built.tree,
                    &control.types,
                    *root,
                    size,
                    &mut *control.text,
                )
            },
            BatchSize::LargeInput,
        );
    });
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
            change(&mut control.built.tree, control.root);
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
            change(&mut control.built.tree, control.root);
            control.frame(Some(&mut reader))
        });
    });
    group.finish();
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

    /// Draws the control once and changes it twice, so no phase times a control that is missing,
    /// empty or still.
    fn check(
        &mut self,
        elements: usize,
        mut change: impl FnMut(&mut UiTree, NodeId),
    ) -> Result<(), String> {
        let mut last = self.frame(None);
        self.check_placed(elements)?;
        if !draws(last.scene()) {
            return Err("the control draws nothing".into());
        }
        for run in ["first", "second"] {
            change(&mut self.built.tree, self.root);
            let next = self.frame(None);
            let stats = next.stats();
            if stats.measured + stats.arranged == 0 && next.scene() == last.scene() {
                return Err(format!("the {run} change causes no work"));
            }
            last = next;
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

fn draws(scene: &Scene) -> bool {
    scene.items().iter().any(|item| match item {
        SceneItem::Fragment(fragment) => fragment
            .commands()
            .iter()
            .any(|command| !matches!(command, Command::Push(_) | Command::Pop)),
        _ => false,
    })
}
