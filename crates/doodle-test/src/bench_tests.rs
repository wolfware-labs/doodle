//! A tick counter replaces the clock, so each phase's result says exactly what it timed.

use crate::bench::control;
use crate::describe;
use crate::matrix_tests::Scratch;
use accesskit::Node;
use artic_core::Object;
use artic_core::dispatcher::Dispatcher;
use artic_core::property::{Affects, Inheritance, Property, PropertyKey, PropertyVisitor};
use artic_core::reactive::{Signal, effect, live_counts};
use artic_core::tree::{NodeId, TreeKind, UiTree};
use artic_element::testing::TemplateHost;
use artic_element::{AccessCx, Element, RenderCx};
use artic_layout::{ArrangeCx, Layoutable, MeasureCx, Rect, Size};
use artic_render::{Color, Layers, PhysicalSize, SceneBuilder};
use criterion::measurement::{Measurement, ValueFormatter};
use criterion::{Criterion, Throughput};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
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
const PHASES: [&str; 6] = [
    "build",
    "layout_cold",
    "layout_again",
    "draw",
    "update",
    "update_accessible",
];

thread_local! {
    static TICKS: Cell<u64> = const { Cell::new(0) };
    static ALIVE: Cell<usize> = const { Cell::new(0) };
    static NEWEST: Cell<u64> = const { Cell::new(0) };
    static TIMED: Cell<bool> = const { Cell::new(false) };
}

fn tick(cost: u64) {
    TICKS.set(TICKS.get() + cost);
}

struct Ticks;

impl Measurement for Ticks {
    type Intermediate = u64;
    type Value = u64;

    fn start(&self) -> u64 {
        TIMED.set(true);
        TICKS.get()
    }

    fn end(&self, start: u64) -> u64 {
        TIMED.set(false);
        TICKS.get() - start
    }

    fn add(&self, a: &u64, b: &u64) -> u64 {
        a + b
    }

    fn zero(&self) -> u64 {
        0
    }

    /// Criterion writes no result for a benchmark that took nothing, so this never gives zero.
    fn to_f64(&self, value: &u64) -> f64 {
        (*value as f64).max(1e-9)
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
/// more than the later ones. Without paint it records only an empty layer. `hook` runs whenever it
/// is measured, drawn or described.
#[derive(Debug)]
struct Probe {
    paints: bool,
    collapsed: bool,
    measured: Cell<bool>,
    hook: Cell<fn(&Probe)>,
    keeps: Cell<bool>,
    number: u64,
    level: Property<u8>,
    opacity: Property<f32>,
}

static LEVEL: PropertyKey<u8> = PropertyKey::new("Level", Affects::RENDER, Inheritance::None);
static OPACITY: PropertyKey<f32> = PropertyKey::new("Opacity", Affects::RENDER, Inheritance::None);

impl Probe {
    fn alloc(tree: &mut UiTree, paints: bool, collapsed: bool) -> NodeId {
        ALIVE.set(ALIVE.get() + 1);
        NEWEST.set(NEWEST.get() + 1);
        tree.alloc_typed(Self {
            paints,
            collapsed,
            measured: Cell::new(false),
            hook: Cell::new(|_| {}),
            keeps: Cell::new(false),
            number: NEWEST.get(),
            level: Property::new(&LEVEL, 0),
            opacity: Property::new(&OPACITY, 1.0),
        })
        .id()
    }

    fn queue_work(&self) {
        let level = self.level;
        Dispatcher::post_local(move || {
            level.get();
            tick(EFFECT);
        });
    }

    /// Queues work that fails once a newer probe exists.
    fn queue_own_work(&self) {
        queue_work_of(self.number, self.level);
    }
}

fn queue_work_of(number: u64, level: Property<u8>) {
    Dispatcher::post_local(move || {
        assert_eq!(NEWEST.get(), number, "the work ran in another control");
        level.get();
    });
}

/// What layout keeps for a probe. As it drops it creates a signal and queues work of its probe.
struct Kept(u64, Property<u8>);

impl Drop for Kept {
    fn drop(&mut self) {
        Signal::new(0);
        queue_work_of(self.0, self.1);
    }
}

/// Creates a signal now and another in a task. While the harness checks a control it creates
/// nothing, because the check refuses a control that leaves more behind with each value.
fn create_while_timed(_: &Probe) {
    if TIMED.get() {
        Signal::new(0);
        Dispatcher::post_local(|| {
            Signal::new(0);
        });
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        ALIVE.set(ALIVE.get() - 1);
    }
}

impl Object for Probe {
    fn visit_properties(&self, visitor: &mut PropertyVisitor<'_>) {
        visitor.visit(&self.level);
        visitor.visit(&self.opacity);
    }
}

impl Layoutable for Probe {
    fn measure(&self, cx: &mut MeasureCx<'_>, available: Size) -> Size {
        tick(MEASURE);
        if !self.measured.replace(true) {
            tick(FIRST_MEASURE);
        }
        self.hook.get()(self);
        if self.keeps.get() {
            cx.set_measured(Kept(self.number, self.level));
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
        self.hook.get()(self);
        if self.paints {
            scene.fill(
                Rect::from_size(cx.size()),
                Color::rgb(self.level.get(), 0, 0),
            );
        } else {
            scene.with_opacity(0.5, |_| {});
        }
    }

    fn layers(&self, _size: Size) -> Layers {
        Layers {
            opacity: self.opacity.get(),
            ..Layers::default()
        }
    }

    fn accessibility(&self, cx: &AccessCx<'_>) -> Node {
        tick(DESCRIBE);
        self.hook.get()(self);
        cx.container()
    }
}

artic_element::element_type!(Probe);

/// A control whose template holds two probes, so its three elements are only there once the
/// template pass has run. [`set_level`] changes the outer probe, and the inner one stays as it is.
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

fn level(tree: &UiTree, root: NodeId) -> Property<u8> {
    let part = tree.children(TreeKind::Visual, root).next();
    tree.get_as::<Probe>(part.unwrap_or(root)).unwrap().level
}

fn set_level(tree: &mut UiTree, root: NodeId, value: &u8) {
    tick(CHANGE);
    level(tree, root).set(*value);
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

/// A list of Criterion's result, with one number per sample: `iters` or `times`.
fn sample(phase: &Path, key: &str) -> Vec<f64> {
    let sample = fs::read(phase.join("new/sample.json")).unwrap();
    let sample: serde_json::Value = serde_json::from_slice(&sample).unwrap();
    let values = sample[key].as_array().unwrap();
    values.iter().map(|value| value.as_f64().unwrap()).collect()
}

/// Ticks per iteration of each phase, by the name of its results folder.
fn time(
    build: impl Fn(&mut UiTree) -> NodeId,
    set: impl Fn(&mut UiTree, NodeId, &u8),
) -> BTreeMap<String, f64> {
    let results = Scratch::new("bench");
    control(
        &mut criterion(&results),
        "probe",
        SIZE,
        3,
        build,
        &[1, 2],
        set,
    );
    fs::read_dir(results.0.join("probe"))
        .unwrap()
        .map(|phase| {
            let phase = phase.unwrap();
            let sum = |key| sample(&phase.path(), key).iter().sum::<f64>();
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
    let ticks = [
        (100_000 + TEMPLATE) as f64,
        layout + (2 * FIRST_MEASURE) as f64,
        layout,
        (2 * RENDER) as f64,
        (CHANGE + RENDER) as f64,
        (CHANGE + RENDER + DESCRIBE) as f64,
    ];
    assert_eq!(
        time(slow(100_000), set_level),
        PHASES.map(String::from).into_iter().zip(ticks).collect(),
    );
}

#[test]
fn a_slow_constructor_has_the_same_update_time() {
    let (fast, slow) = (time(slow(1), set_level), time(slow(1_000_000), set_level));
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
        |tree, root, value| {
            reading.set(*value);
            set_level(tree, root, value);
        },
    );
    assert_eq!(times["update"], (EFFECT + CHANGE + RENDER) as f64);
}

/// The message `control` panics with. Nothing may be timed before the panic.
fn rejection<V>(
    size: PhysicalSize,
    elements: usize,
    build: impl Fn(&mut UiTree) -> NodeId,
    values: &[V],
    set: impl Fn(&mut UiTree, NodeId, &V),
) -> String {
    let results = Scratch::new("rejected");
    let mut c = criterion(&results);
    let panic = catch_unwind(AssertUnwindSafe(|| {
        control(&mut c, "probe", size, elements, build, values, set);
    }))
    .expect_err("the control should be rejected");
    assert_eq!(fs::read_dir(&results.0).unwrap().count(), 0);
    *panic.downcast::<String>().unwrap()
}

#[test]
fn rejects_a_control_that_draws_nothing() {
    assert_eq!(
        rejection(
            SIZE,
            1,
            |tree| Probe::alloc(tree, false, false),
            &[1, 2],
            set_level
        ),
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
            rejection(
                size,
                1,
                |tree| Probe::alloc(tree, true, collapsed),
                &[1, 2],
                set_level
            ),
            "probe: layout gives the control no space",
        );
    }
}

#[test]
fn rejects_another_number_of_elements() {
    for elements in [2, 4] {
        assert_eq!(
            rejection(SIZE, elements, templated, &[1, 2], set_level),
            format!("probe: elements placed: 3, expected {elements}"),
        );
    }
    let collapsed_part = |tree: &mut UiTree| {
        let host = TemplateHost::new(|tree| Probe::alloc(tree, true, true));
        tree.alloc_typed(host).id()
    };
    assert_eq!(
        rejection(SIZE, 2, collapsed_part, &[1, 2], set_level),
        "probe: elements placed: 1, expected 2",
    );
}

#[test]
fn work_queued_by_layout_and_drawing_is_not_timed_there() {
    let times = time(
        |tree| {
            let root = Probe::alloc(tree, true, false);
            let probe = tree.get_as::<Probe>(root).unwrap();
            probe.hook.set(Probe::queue_work);
            for _ in 0..2 {
                let child = Probe::alloc(tree, true, false);
                tree.link_both(root, None, child).unwrap();
            }
            root
        },
        set_level,
    );
    let layout = 3 * (MEASURE + ARRANGE);
    assert_eq!(times["layout_cold"], (layout + 3 * FIRST_MEASURE) as f64);
    assert_eq!(times["layout_again"], layout as f64);
    assert_eq!(times["draw"], (3 * RENDER) as f64);
}

fn hooked(hook: fn(&Probe)) -> impl Fn(&mut UiTree) -> NodeId {
    move |tree| {
        let root = Probe::alloc(tree, true, false);
        tree.get_as::<Probe>(root).unwrap().hook.set(hook);
        root
    }
}

#[test]
fn queued_work_of_the_checked_control_stays_out_of_the_next() {
    let results = Scratch::new("checked");
    let build = hooked(Probe::queue_own_work);
    control(
        &mut criterion(&results),
        "probe",
        SIZE,
        1,
        build,
        &[1, 2],
        set_level,
    );
}

/// Each benchmark runs alone, so the message names the one that leaves something behind.
#[test]
fn what_a_control_creates_in_any_benchmark_ends_with_it() {
    let build = hooked(create_while_timed);
    for phase in PHASES {
        let before = live_counts();
        let results = Scratch::new("owner");
        control(
            &mut criterion(&results).with_filter(format!("probe/{phase}$")),
            "probe",
            SIZE,
            1,
            |tree| {
                let root = build(tree);
                create_while_timed(tree.get_as::<Probe>(root).unwrap());
                root
            },
            &[1, 2],
            |tree, root, value| {
                create_while_timed(tree.get_as::<Probe>(root).unwrap());
                set_level(tree, root, value);
            },
        );
        assert_eq!(live_counts(), before, "{phase}");
    }
}

#[test]
fn what_layout_keeps_ends_with_its_control() {
    let before = live_counts();
    let results = Scratch::new("kept");
    control(
        &mut criterion(&results),
        "probe",
        SIZE,
        1,
        |tree| {
            let root = Probe::alloc(tree, true, false);
            tree.get_as::<Probe>(root).unwrap().keeps.set(true);
            root
        },
        &[1, 2],
        set_level,
    );
    assert_eq!(live_counts(), before);
}

#[test]
fn what_a_control_creates_in_describe_ends_with_it() {
    let before = live_counts();
    describe(
        SIZE,
        hooked(|_| {
            Signal::new(0);
        }),
    );
    assert_eq!(live_counts(), before);
}

/// A large batch holds several inputs only in a sample of more than 1,000 iterations, so this
/// measures for longer until it has one.
#[test]
fn only_one_control_is_alive_at_a_time() {
    let build = hooked(Probe::queue_own_work);
    for phase in ["build", "layout_cold"] {
        let mut time = Duration::from_secs(1);
        let mut longest = 0.0;
        while longest <= 1_000.0 {
            let results = Scratch::new("alive");
            control(
                &mut criterion(&results)
                    .with_filter(format!("probe/{phase}"))
                    .measurement_time(time),
                "probe",
                SIZE,
                1,
                |tree| {
                    assert_eq!(ALIVE.get(), 0, "another control is still alive");
                    build(tree)
                },
                &[1, 2],
                set_level,
            );
            let iters = sample(&results.0.join("probe").join(phase), "iters");
            longest = iters.into_iter().fold(0.0, f64::max);
            time *= 2;
        }
    }
}

#[test]
fn rejects_fewer_than_two_values() {
    for values in [&[][..], &[1]] {
        assert_eq!(
            rejection(SIZE, 3, templated, values, set_level),
            format!("probe: got {} values, needs at least two", values.len()),
        );
    }
}

#[test]
fn rejects_a_step_that_causes_no_work() {
    for (values, still) in [([1, 1, 2], 1), ([1, 2, 2], 2), ([1, 2, 1], 0)] {
        assert_eq!(
            rejection(SIZE, 3, templated, &values, set_level),
            format!("probe: setting values[{still}] causes no work"),
        );
    }
}

#[test]
fn rejects_a_value_that_draws_differently_the_second_time() {
    let add = |tree: &mut UiTree, root, by: &u8| {
        let level = level(tree, root);
        level.set((level.get() + by).min(100));
    };
    assert_eq!(
        rejection(SIZE, 3, templated, &[1, 2], add),
        "probe: values[1] draws differently the second time",
    );
}

#[test]
fn rejects_an_opacity_that_differs_the_second_time() {
    let fade = |tree: &mut UiTree, root, by: &f32| {
        let opacity = tree.get_as::<Probe>(root).unwrap().opacity;
        opacity.set(opacity.get() * by);
    };
    assert_eq!(
        rejection(
            SIZE,
            1,
            |tree| Probe::alloc(tree, true, false),
            &[0.9, 0.8],
            fade,
        ),
        "probe: values[1] draws differently the second time",
    );
}

#[test]
fn rejects_a_change_that_adds_an_element_each_time() {
    let grow = |tree: &mut UiTree, root, value: &u8| {
        let child = Probe::alloc(tree, true, false);
        tree.link_both(root, None, child).unwrap();
        level(tree, root).set(*value);
    };
    assert_eq!(
        rejection(
            SIZE,
            1,
            |tree| Probe::alloc(tree, true, false),
            &[1, 2],
            grow,
        ),
        "probe: values[1] draws differently the second time",
    );
}

#[test]
fn rejects_a_change_that_leaves_an_effect_behind() {
    let leave = |tree: &mut UiTree, root, value: &u8| {
        effect(|| {});
        set_level(tree, root, value);
    };
    assert_eq!(
        rejection(SIZE, 3, templated, &[1, 2], leave),
        "probe: setting the values leaves signals or effects behind",
    );
}

#[test]
fn a_drawing_may_depend_on_the_value_before() {
    let before = Cell::new(0);
    time(templated, |tree, root, value| {
        set_level(tree, root, &(before.replace(*value) * 16 + value));
    });
}

#[test]
fn a_change_may_replace_an_element() {
    let results = Scratch::new("replace");
    control(
        &mut criterion(&results),
        "probe",
        SIZE,
        2,
        |tree| {
            let root = Probe::alloc(tree, true, false);
            let child = Probe::alloc(tree, true, false);
            tree.link_both(root, None, child).unwrap();
            root
        },
        &[1, 2],
        |tree, root, value| {
            let old = tree.children(TreeKind::Visual, root).next().unwrap();
            tree.free(old);
            let child = Probe::alloc(tree, true, false);
            tree.link_both(root, None, child).unwrap();
            level(tree, root).set(*value);
        },
    );
}

#[test]
fn every_phase_continues_with_the_next_value() {
    let set = RefCell::new(Vec::new());
    let results = Scratch::new("order");
    // So many that a phase that starts over hardly ever does so at the first value.
    let values: Vec<u8> = (1..=251).collect();
    control(
        &mut criterion(&results),
        "probe",
        SIZE,
        3,
        templated,
        &values,
        |tree, root, value| {
            set.borrow_mut().push(*value);
            set_level(tree, root, value);
        },
    );
    let set = set.into_inner();
    let expected: Vec<u8> = values.into_iter().cycle().take(set.len()).collect();
    assert_eq!(set, expected);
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
            &[(), ()],
            |tree, root, ()| {
                let part = tree.children(TreeKind::Visual, root).next().unwrap();
                tree.mark_dirty(part, affects);
            },
        );
    }
}
