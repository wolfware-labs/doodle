use accesskit::{Node, Role};
use artic_core::Object;
use artic_core::property::PropertyVisitor;
use artic_core::tree::{Handle, UiTree};
use artic_element::{AccessCx, Element, RenderCx};
use artic_layout::{ArrangeCx, Layoutable, MeasureCx, Rect, Size};
use artic_render::{Color, Layers, SceneBuilder};

#[derive(Debug)]
pub enum Swatch {
    Readings,
    Pressure,
    Hidden,
    Level,
}

impl Swatch {
    pub fn build(tree: &mut UiTree) -> Handle<Self> {
        tree.alloc_typed(Self::Readings)
    }

    pub fn with_children(tree: &mut UiTree) -> Handle<Self> {
        let root = Self::build(tree);
        for reading in [Self::Pressure, Self::Hidden, Self::Level] {
            let child = tree.alloc_typed(reading);
            tree.link_both(root.id(), None, child.id())
                .expect("link a fresh reading");
        }
        root
    }
}

impl Object for Swatch {
    fn visit_properties(&self, _visitor: &mut PropertyVisitor<'_>) {}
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
        scene.fill(Rect::from_size(cx.size()), Color::rgb(0, 0, 255));
    }

    fn layers(&self, _size: Size) -> Layers {
        Layers {
            visible: !matches!(self, Self::Hidden),
            ..Layers::default()
        }
    }

    fn accessibility(&self, cx: &AccessCx<'_>) -> Node {
        let mut node = cx.container();
        match self {
            Self::Readings => {
                node.set_role(Role::Group);
                node.set_label("Readings");
            }
            Self::Pressure => {
                node.set_role(Role::Meter);
                node.set_label("Pressure");
                node.set_value("7 bar");
                node.set_numeric_value(7.0);
                node.set_min_numeric_value(0.0);
                node.set_max_numeric_value(10.0);
            }
            Self::Hidden => node.set_label("Hidden"),
            Self::Level => {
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
