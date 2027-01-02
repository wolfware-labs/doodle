//! A fixed-size control can draw a measured paragraph or read its properties while drawing.

use artic_controls::StackPanel;
use artic_core::reactive::flush_effects;
use artic_core::tree::{NodeId, UiTree};
use artic_element::{Children, ElementImpl, ElementTypes, RenderCx};
use artic_layout::text::{
    Paragraph, ParagraphStyle, StyledText, TextEngine, TextLimits, TextStyle,
};
use artic_layout::{MeasureCx, Point, Rect, Size};
use artic_macros::element;
use artic_platform::{Axes, Clock, DisplayId, Frame, FrameServices, Pipeline, SurfaceInfo};
use artic_render::{Color, Command, PhysicalSize, SceneBuilder, SceneItem, Stroke, SurfaceId};
use doodle_core::{Density, DensityGroup, ScaleGroup, ScaleGroupMethods, ValueGroup};

#[element]
#[derive(Debug)]
struct Readout {
    #[ui(flatten)]
    scale: ScaleGroup,
    #[ui(flatten)]
    value: ValueGroup,
    #[ui(flatten)]
    density: DensityGroup,
    text: bool,
}

fn shape(engine: &mut dyn TextEngine, text: &str) -> Paragraph {
    engine.paragraph(
        &StyledText::plain(text, TextStyle::new(Default::default(), 14.0)),
        &ParagraphStyle::default(),
        TextLimits::NONE,
    )
}

impl ElementImpl for Readout {
    fn measure_override(&self, cx: &mut MeasureCx<'_>, _: Size) -> Size {
        if self.text {
            let label = format!(
                "{} {} {} {:?}",
                self.scale.minimum.get(),
                self.scale.maximum.get(),
                self.value.value.get(),
                self.density.density.get()
            );
            let paragraph = shape(cx.text(), &label);
            cx.set_measured(paragraph);
        }
        Size::new(240.0, 40.0)
    }

    fn render(&self, cx: &mut RenderCx<'_>, scene: &mut SceneBuilder) {
        let ink = Color::rgb(0, 0, 0);
        if self.text {
            scene.text(cx.layout_result::<Paragraph>().unwrap(), Point::ZERO, ink);
        } else {
            let weight = match self.density.density.get() {
                Density::Compact => 1.0,
                Density::Comfortable => 2.0,
                Density::Touch => 3.0,
            };
            let width = self.scale.maximum.get() - self.scale.minimum.get()
                + self.value.value.get()
                + weight;
            scene.stroke(
                Rect::new(10.0, 10.0, 200.0, 20.0),
                ink,
                Stroke::new(width as f32),
            );
        }
    }
}

fn drawing(frame: &Frame, node: NodeId) -> &Command {
    frame
        .scene()
        .items()
        .iter()
        .find_map(|item| match item {
            SceneItem::Fragment(fragment) if fragment.node() == node => {
                let [command] = fragment.commands() else {
                    panic!("expected one drawing command");
                };
                Some(command)
            }
            _ => None,
        })
        .expect("the scene includes the readout")
}

enum Expected {
    Text(&'static str),
    Width(f32),
}

fn check(set: impl Fn(&Readout), expected: Expected) {
    let mut tree = UiTree::new();
    let root = StackPanel::default().build(&mut tree);
    let text = Readout {
        text: true,
        ..Readout::default()
    }
    .maximum(10.0)
    .build(&mut tree);
    let direct = Readout::default().maximum(10.0).build(&mut tree);
    for child in [text, direct] {
        Children::add(&mut tree, root.id(), child.id());
    }
    let target = match expected {
        Expected::Text(_) => text,
        Expected::Width(_) => direct,
    };

    let mut pipeline = Pipeline::new();
    let types = ElementTypes::from_link_time();
    let clock = Clock::frozen();
    let mut engine = artic_test::text::engine();
    let info = SurfaceInfo {
        size: PhysicalSize::new(240, 80),
        scale: 1.0,
        display: DisplayId::new(1),
        refresh_rate: None,
    };
    let mut prepare = |tree: &mut UiTree| {
        flush_effects();
        pipeline.prepare(
            tree,
            root.id(),
            SurfaceId::new(1),
            &info,
            &mut FrameServices::new(&types, &mut engine, &clock),
            Axes::NONE,
        )
    };

    let first = prepare(&mut tree);
    assert_eq!(first.stats().measured, 3);
    set(target.get(&tree));
    let changed = prepare(&mut tree);
    set(target.get(&tree));
    let repeated = prepare(&mut tree);

    let command = drawing(&changed, target.id());
    let correct = match (expected, command) {
        (Expected::Text(label), Command::Text { paragraph, .. }) => {
            *paragraph == shape(&mut engine, label)
        }
        (Expected::Width(width), Command::Stroke { stroke, .. }) => stroke.width == width,
        _ => false,
    };
    let stats = changed.stats();
    assert_eq!(
        (
            stats.measured,
            stats.recorded,
            correct,
            command != drawing(&first, target.id())
        ),
        (1, 1, true, true),
        "measured, recorded, expected drawing, changed drawing"
    );
    assert_eq!(
        (repeated.stats().measured, repeated.stats().recorded),
        (0, 0)
    );
    assert_eq!(repeated.scene(), changed.scene());
}

#[test]
fn text_minimum() {
    check(
        |r| r.scale.minimum.set(1.0),
        Expected::Text("1 10 0 Comfortable"),
    );
}

#[test]
fn text_maximum() {
    check(
        |r| r.scale.maximum.set(8.0),
        Expected::Text("0 8 0 Comfortable"),
    );
}

#[test]
fn text_value() {
    check(
        |r| r.value.value.set(4.0),
        Expected::Text("0 10 4 Comfortable"),
    );
}

#[test]
fn text_density() {
    check(
        |r| r.density.density.set(Density::Touch),
        Expected::Text("0 10 0 Touch"),
    );
}

#[test]
fn direct_minimum() {
    check(|r| r.scale.minimum.set(1.0), Expected::Width(11.0));
}

#[test]
fn direct_maximum() {
    check(|r| r.scale.maximum.set(8.0), Expected::Width(10.0));
}

#[test]
fn direct_value() {
    check(|r| r.value.value.set(4.0), Expected::Width(16.0));
}

#[test]
fn direct_density() {
    check(
        |r| r.density.density.set(Density::Touch),
        Expected::Width(13.0),
    );
}
