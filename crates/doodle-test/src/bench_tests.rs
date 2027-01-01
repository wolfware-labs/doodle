//! A tick counter replaces the clock, so each phase's result says exactly what it timed.

use crate::bench::control;
use crate::matrix_tests::Scratch;
use accesskit::Node;
use artic_core::Object;
use artic_core::property::{Affects, Inheritance, Property, PropertyKey, PropertyVisitor};
use artic_core::reactive::{Signal, effect};
use artic_core::tree::{NodeId, TreeKind, UiTree};
use artic_element::testing::TemplateHost;
use artic_element::{AccessCx, Element, RenderCx};
use artic_layout::{ArrangeCx, Layoutable, MeasureCx, Rect, Size};
use artic_render::{Color, PhysicalSize, SceneBuilder};
use criterion::measurement::{Measurement, ValueFormatter};
use criterion::{Criterion, Throughput};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

const SIZE: PhysicalSize = PhysicalSize::new(32, 24);
const EFFECT: u64 = 100_000_000;
const FIRST_MEASURE: u64 = 10_000_000;
const DESCRIBE: u64 = 1_000_000;
const TEMPLATE: u64 = 10_000;
const MEASURE: u64 = 1_000;
const ARRANGE: u64 = 100;
const RENDER: u64 = 10;
const CHANGE: u64 = 1;

thread_local! {
    static TICKS: Cell<u64> = const { Cell::new(0) };
}

fn tick(cost: u64) {
    TICKS.set(TICKS.get() + cost);
}

struct Ticks;

impl Measurement for Ticks {
    type Intermediate = u64;
    type Value = u64;

    fn start(&self) -> u64 {
        TICKS.get()
    }

    fn end(&self, start: u64) -> u64 {
        TICKS.get() - start
    }

    fn add(&self, a: &u64, b: &u64) -> u64 {
        a + b
    }

    fn zero(&self) -> u64 {
        0
    }

    fn to_f64(&self, value: &u64) -> f64 {
        *value as f64
    }

    fn formatter(&self) -> &dyn ValueFormatter {
        self
    }
}

impl ValueFormatter for Ticks {
    fn scale_values(&self, _typical: f64, _values: &mut [f64]) -> &'static str {
        "ticks"
    }

    fn scale_throughputs(&self, _: f64, _: &Throughput, _: &mut [f64]) -> &'static str {
        "ticks"
    }

    fn scale_for_machines(&self, _values: &mut [f64]) -> &'static str {
        "ticks"
    }
}

/// An element that counts how often it is laid out, drawn and described. Its first measure costs
/// more than the later ones. Without paint it records only an empty layer.
#[derive(Debug)]
struct Probe {
    paints: bool,
    collapsed: bool,
    measured: Cell<bool>,
    level: Property<u8>,
}

static LEVEL: PropertyKey<u8> = PropertyKey::new("Level", Affects::RENDER, Inheritance::None);

impl Probe {
    fn alloc(tree: &mut UiTree, paints: bool, collapsed: bool) -> NodeId {
        tree.alloc_typed(Self {
            paints,
            collapsed,
            measured: Cell::new(false),
            level: Property::new(&LEVEL, 0),
        })
        .id()
    }
}

impl Object for Probe {
    fn visit_properties(&self, visitor: &mut PropertyVisitor<'_>) {
        visitor.visit(&self.level);
    }
}

impl Layoutable for Probe {
    fn measure(&self, cx: &mut MeasureCx<'_>, available: Size) -> Size {
        tick(MEASURE);
        if !self.measured.replace(true) {
            tick(FIRST_MEASURE);
        }
        cx.measure_children(available);
        available
    }

    fn arrange(&self, cx: &mut ArrangeCx<'_>, rect: Rect) {
        tick(ARRANGE);
        cx.arrange_children(Rect::from_size(rect.size()));
    }

    fn collapsed(&self) -> bool {
        self.collapsed
    }
}

impl Element for Probe {
    fn render(&self, cx: &mut RenderCx<'_>, scene: &mut SceneBuilder) {
        tick(RENDER);
        if self.paints {
            scene.fill(
                Rect::from_size(cx.size()),
                Color::rgb(self.level.get(), 0, 0),
            );
        } else {
            scene.with_opacity(0.5, |_| {});
        }
    }

    fn accessibility(&self, cx: &AccessCx<'_>) -> Node {
        tick(DESCRIBE);
        cx.container()
    }
}

artic_element::element_type!(Probe);

/// A control whose template holds two probes, so its three elements are only there once the
/// template pass has run. [`raise`] changes the outer probe, and the inner one stays as it is.
fn templated(tree: &mut UiTree) -> NodeId {
    tree.alloc_typed(TemplateHost::new(|tree| {
        tick(TEMPLATE);
        let outer = Probe::alloc(tree, true, false);
        let inner = Probe::alloc(tree, true, false);
        tree.link_both(outer, None, inner).unwrap();
        outer
    }))
    .id()
}

fn raise(tree: &mut UiTree, root: NodeId) {
    tick(CHANGE);
    let part = tree.children(TreeKind::Visual, root).next();
    let probe = tree.get_as::<Probe>(part.unwrap_or(root)).unwrap();
    probe.level.set(probe.level.get().wrapping_add(1));
}

fn criterion(results: &Scratch) -> Criterion<Ticks> {
    Criterion::default()
        .with_measurement(Ticks)
        .output_directory(&results.0)
        .without_plots()
        .sample_size(10)
        .nresamples(2_000)
        .warm_up_time(Duration::from_millis(1))
        .measurement_time(Duration::from_millis(1))
}

/// Ticks per iteration of each phase, by the name of its results folder.
fn time(
    build: impl Fn(&mut UiTree) -> NodeId,
    change: impl FnMut(&mut UiTree, NodeId),
) -> BTreeMap<String, f64> {
    let results = Scratch::new("bench");
    control(&mut criterion(&results), "probe", SIZE, 3, build, change);
    fs::read_dir(results.0.join("probe"))
        .unwrap()
        .map(|phase| {
            let phase = phase.unwrap();
            let sample = fs::read(phase.path().join("new/sample.json")).unwrap();
            let sample: serde_json::Value = serde_json::from_slice(&sample).unwrap();
            let sum = |key: &str| -> f64 {
                let values = sample[key].as_array().unwrap();
                values.iter().map(|value| value.as_f64().unwrap()).sum()
            };
            let name = phase.file_name().into_string().unwrap();
            (name, sum("times") / sum("iters"))
        })
        .collect()
}

fn slow(constructor: u64) -> impl Fn(&mut UiTree) -> NodeId {
    move |tree| {
        tick(constructor);
        templated(tree)
    }
}

#[test]
fn each_phase_appears_once_and_times_only_its_own_work() {
    let layout = (2 * (MEASURE + ARRANGE)) as f64;
    let expected = [
        ("build", (100_000 + TEMPLATE) as f64),
        ("layout_cold", layout + (2 * FIRST_MEASURE) as f64),
        ("layout_again", layout),
        ("draw", (2 * RENDER) as f64),
        ("update", (CHANGE + RENDER) as f64),
        ("update_accessible", (CHANGE + RENDER + DESCRIBE) as f64),
    ];
    assert_eq!(
        time(slow(100_000), raise),
        expected.map(|(name, ticks)| (name.into(), ticks)).into(),
    );
}

#[test]
fn a_slow_constructor_has_the_same_update_time() {
    let (fast, slow) = (time(slow(1), raise), time(slow(1_000_000), raise));
    assert!(slow["build"] > fast["build"]);
    assert_eq!(slow["update"], fast["update"]);
}

#[test]
fn an_update_runs_the_effects_of_its_own_control_only() {
    let reading = Signal::new(0);
    let times = time(
        |tree| {
            effect(move || {
                reading.get();
                tick(EFFECT);
            });
            templated(tree)
        },
        |tree, root| {
            reading.update(|reading| *reading += 1);
            raise(tree, root);
        },
    );
    assert_eq!(times["update"], (EFFECT + CHANGE + RENDER) as f64);
}

/// The message `control` panics with. Nothing may be timed before the panic.
fn rejection(
    size: PhysicalSize,
    elements: usize,
    build: impl Fn(&mut UiTree) -> NodeId,
    change: impl FnMut(&mut UiTree, NodeId),
) -> String {
    let results = Scratch::new("rejected");
    let mut c = criterion(&results);
    let panic = catch_unwind(AssertUnwindSafe(|| {
        control(&mut c, "probe", size, elements, build, change);
    }))
    .expect_err("the control should be rejected");
    assert_eq!(fs::read_dir(&results.0).unwrap().count(), 0);
    *panic.downcast::<String>().unwrap()
}

#[test]
fn rejects_a_control_that_draws_nothing() {
    assert_eq!(
        rejection(SIZE, 1, |tree| Probe::alloc(tree, false, false), raise),
        "probe: the control draws nothing",
    );
}

#[test]
fn rejects_a_control_that_layout_does_not_place() {
    for (size, collapsed) in [
        (SIZE, true),
        (PhysicalSize::new(0, 24), false),
        (PhysicalSize::new(32, 0), false),
    ] {
        assert_eq!(
            rejection(size, 1, |tree| Probe::alloc(tree, true, collapsed), raise),
            "probe: layout gives the control no space",
        );
    }
}

#[test]
fn rejects_another_number_of_elements() {
    for elements in [2, 4] {
        assert_eq!(
            rejection(SIZE, elements, templated, raise),
            format!("probe: elements placed: 3, expected {elements}"),
        );
    }
    let collapsed_part = |tree: &mut UiTree| {
        let host = TemplateHost::new(|tree| Probe::alloc(tree, true, true));
        tree.alloc_typed(host).id()
    };
    assert_eq!(
        rejection(SIZE, 2, collapsed_part, raise),
        "probe: elements placed: 1, expected 2",
    );
}

#[test]
fn rejects_a_change_that_causes_no_work() {
    assert_eq!(
        rejection(SIZE, 3, templated, |_, _| {}),
        "probe: the first change causes no work",
    );
    let mut runs = 0;
    assert_eq!(
        rejection(SIZE, 3, templated, |tree, root| {
            runs += 1;
            if runs == 1 {
                raise(tree, root);
            }
        }),
        "probe: the second change causes no work",
    );
}

#[test]
fn layout_work_alone_counts_as_work() {
    for affects in [Affects::LAYOUT, Affects::PARENT_ARRANGE] {
        let results = Scratch::new("layout");
        control(
            &mut criterion(&results),
            "probe",
            SIZE,
            3,
            templated,
            |tree, root| {
                let part = tree.children(TreeKind::Visual, root).next().unwrap();
                tree.mark_dirty(part, affects);
            },
        );
    }
}
