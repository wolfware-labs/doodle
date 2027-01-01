use accesskit::{Node, Role};
use artic_core::Object;
use artic_core::property::{Affects, Inheritance, Property, PropertyKey, PropertyVisitor};
use artic_core::tree::{Handle, UiTree};
use artic_element::{AccessCx, Element, RenderCx};
use artic_layout::{ArrangeCx, Layoutable, MeasureCx, Rect, Size};
use artic_render::{Color, Layers, SceneBuilder};

static COLOR: PropertyKey<Color> = PropertyKey::new("Color", Affects::RENDER, Inheritance::None);

#[derive(Debug)]
enum Kind {
    Readings,
    Pressure,
    Hidden,
    Level,
}

#[derive(Debug)]
pub struct Swatch {
    kind: Kind,
    pub color: Property<Color>,
}

impl Swatch {
    pub fn build(tree: &mut UiTree) -> Handle<Self> {
        tree.alloc_typed(Self::new(Kind::Readings))
    }

    fn new(kind: Kind) -> Self {
        Self {
            kind,
            color: Property::new(&COLOR, Color::rgb(255, 0, 0)),
        }
    }

    pub fn with_children(tree: &mut UiTree) -> Handle<Self> {
        let root = Self::build(tree);
        for kind in [Kind::Pressure, Kind::Hidden, Kind::Level] {
            let child = tree.alloc_typed(Self::new(kind));
            tree.link_both(root.id(), None, child.id())
                .expect("link a fresh reading");
        }
        root
    }
}

impl Object for Swatch {
    fn visit_properties(&self, visitor: &mut PropertyVisitor<'_>) {
        visitor.visit(&self.color);
    }
}

impl Layoutable for Swatch {
    fn measure(&self, cx: &mut MeasureCx<'_>, available: Size) -> Size {
        cx.measure_children(available)
    }

    fn arrange(&self, cx: &mut ArrangeCx<'_>, rect: Rect) {
        cx.arrange_children(Rect::from_size(rect.size()));
    }
}

impl Element for Swatch {
    fn render(&self, cx: &mut RenderCx<'_>, scene: &mut SceneBuilder) {
        scene.fill(Rect::from_size(cx.size()), self.color.get());
    }

    fn layers(&self, _size: Size) -> Layers {
        Layers {
            visible: !matches!(self.kind, Kind::Hidden),
            ..Layers::default()
        }
    }

    fn accessibility(&self, cx: &AccessCx<'_>) -> Node {
        let mut node = cx.container();
        match self.kind {
            Kind::Readings => {
                node.set_role(Role::Group);
                node.set_label("Readings");
            }
            Kind::Pressure => {
                node.set_role(Role::Meter);
                node.set_label("Pressure");
                node.set_value("7 bar");
                node.set_numeric_value(7.0);
                node.set_min_numeric_value(0.0);
                node.set_max_numeric_value(10.0);
            }
            Kind::Hidden => node.set_label("Hidden"),
            Kind::Level => {
                node.set_role(Role::Meter);
                node.set_label("Level");
                node.set_value("25%");
                node.set_numeric_value(25.0);
                node.set_min_numeric_value(0.0);
                node.set_max_numeric_value(100.0);
                node.set_disabled();
            }
        }
        node
    }
}

artic_element::element_type!(Swatch);
