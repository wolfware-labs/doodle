//! Compare grouped and inline properties, then measure writes and density lookups.

#[path = "../tests/support/grouped.rs"]
mod grouped;

use std::fmt::Debug;
use std::hint::black_box;

use artic_core::event::Event;
use artic_core::property::{Affects, Property};
use artic_core::tree::UiTree;
use artic_element::{Children, ElementImpl};
use artic_macros::element;
use artic_registry::UiType;
use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use doodle_core::{Density, DensityGroupMethods, ScaleGroupMethods, ValueGroupMethods};
use grouped::{Grouped, property_names};

#[element]
#[derive(Debug)]
struct Inline {
    #[ui(affects = layout | render)]
    minimum: Property<f64>,
    #[ui(default = 100.0, affects = layout | render)]
    maximum: Property<f64>,
    #[ui(affects = layout | render)]
    value: Property<f64>,
    #[ui(inherits, affects = layout | render)]
    density: Property<Density>,
    #[ui]
    _value_changed: Event<f64>,
}

impl ElementImpl for Inline {}

fn equivalent<T: Copy + Debug + PartialEq>(grouped: Property<T>, inline: Property<T>) {
    assert_eq!(grouped.get(), inline.get());
    assert_eq!(grouped.key().affects(), inline.key().affects());
}

fn check_controls() {
    assert_eq!(
        property_names(Grouped::TYPE_INFO),
        property_names(Inline::TYPE_INFO)
    );
    let mut tree = UiTree::new();
    let grouped = Grouped::default().build(&mut tree);
    let inline = Inline::default().build(&mut tree);
    let grouped = grouped.get(&tree);
    let inline = inline.get(&tree);
    equivalent(grouped.scale.minimum, inline.minimum);
    equivalent(grouped.scale.maximum, inline.maximum);
    equivalent(grouped.value.value, inline.value);
    equivalent(grouped.density.density, inline.density);
}

fn build(c: &mut Criterion) {
    check_controls();
    c.bench_function("build/grouped", |b| {
        b.iter_batched_ref(
            UiTree::new,
            |tree| {
                Grouped::default()
                    .minimum(1.0)
                    .maximum(11.0)
                    .value(6.4)
                    .density(Density::Touch)
                    .build(tree)
            },
            BatchSize::LargeInput,
        )
    });
    c.bench_function("build/inline", |b| {
        b.iter_batched_ref(
            UiTree::new,
            |tree| {
                Inline::default()
                    .minimum(1.0)
                    .maximum(11.0)
                    .value(6.4)
                    .density(Density::Touch)
                    .build(tree)
            },
            BatchSize::LargeInput,
        )
    });
}

fn writes<T: Copy + PartialEq + 'static>(
    c: &mut Criterion,
    name: &str,
    field: impl Fn(&Grouped) -> Property<T>,
    initial: T,
    changed: T,
) {
    let both = Affects::LAYOUT | Affects::RENDER;
    let prepare = || {
        let mut tree = UiTree::new();
        let control = Grouped::default().build(&mut tree);
        let property = field(control.get(&tree));
        property.set(initial);
        tree.clear_dirty(control.id(), both);
        (tree, control.id(), property)
    };
    for (case, value, expected) in [("changed", changed, both), ("same", initial, Affects::NONE)] {
        let (tree, node, property) = prepare();
        property.set(value);
        assert_eq!(tree.dirty(node), expected);
        c.bench_function(&format!("set/{name}/{case}"), |b| {
            b.iter_batched_ref(
                prepare,
                |(_, _, property)| property.set(black_box(value)),
                BatchSize::LargeInput,
            )
        });
    }
}

fn properties(c: &mut Criterion) {
    writes(c, "minimum", |g| g.scale.minimum, 1.0, 2.0);
    writes(c, "maximum", |g| g.scale.maximum, 11.0, 12.0);
    writes(c, "value", |g| g.value.value, 6.4, 7.5);
    writes(
        c,
        "density",
        |g| g.density.density,
        Density::Compact,
        Density::Touch,
    );
}

fn density(c: &mut Criterion) {
    let mut tree = UiTree::new();
    let parent = Grouped::default().density(Density::Touch).build(&mut tree);
    let child = Grouped::default().build(&mut tree);
    Children::add(&mut tree, parent.id(), child.id());
    let inherited = child.get(&tree).density.density;
    assert_eq!(inherited.get(), Density::Touch);
    c.bench_function("density/inherited", |b| b.iter(|| inherited.get()));

    assert_eq!("TOUCH".parse::<Density>(), Ok(Density::Touch));
    assert!("narrow".parse::<Density>().is_err());
    c.bench_function("density/parse", |b| {
        b.iter(|| black_box("TOUCH").parse::<Density>())
    });
    c.bench_function("density/parse_error", |b| {
        b.iter(|| black_box("narrow").parse::<Density>())
    });
}

criterion_group!(benches, build, properties, density);
criterion_main!(benches);
