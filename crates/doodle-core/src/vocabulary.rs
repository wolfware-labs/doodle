//! Names shared across controls in Doodle Specification 1.

use NameKind::{Event, Property};

/// A member of a shared set in [`SHARED`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SharedName {
    /// The set a control adopts, such as `Scale`.
    pub set: &'static str,
    /// The member's exact spelling in XAML.
    pub name: &'static str,
    /// How a control declares this member.
    pub kind: NameKind,
}

/// The two kinds of shared members.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameKind {
    /// A property such as `Value`.
    Property,
    /// An event such as `ValueChanged`.
    Event,
}

const fn shared(set: &'static str, name: &'static str, kind: NameKind) -> SharedName {
    SharedName { set, name, kind }
}

/// Properties and events in the order of the shared vocabulary table.
///
/// ```
/// use doodle_core::{NameKind, SHARED};
///
/// assert!(SHARED.iter().any(|entry| {
///     entry.set == "Scale" && entry.name == "Maximum" && entry.kind == NameKind::Property
/// }));
/// ```
pub static SHARED: &[SharedName] = &[
    shared("Density", "Density", Property),
    shared("Field", "Error", Property),
    shared("Field", "Help", Property),
    shared("Field", "IsReadOnly", Property),
    shared("Field", "Label", Property),
    shared("Field", "Prefix", Property),
    shared("Field", "Suffix", Property),
    shared("ItemTemplate", "ItemTemplate", Property),
    shared("Items", "Items", Property),
    shared("Look", "Look", Property),
    shared("Scale", "Maximum", Property),
    shared("Scale", "Minimum", Property),
    shared("Selected", "Selected", Property),
    shared("Selected", "SelectedChanged", Event),
    shared("Value", "Value", Property),
    shared("Value", "ValueChanged", Event),
];

/// Rejected spellings paired with the names to suggest instead.
/// Match the entire spelling, including case.
///
/// ```
/// use doodle_core::OTHER_NAMES;
///
/// assert!(OTHER_NAMES.contains(&("MaxValue", "Maximum")));
/// ```
pub static OTHER_NAMES: &[(&str, &str)] = &[
    ("Data", "Items"),
    ("ItemsSource", "Items"),
    ("Max", "Maximum"),
    ("MaxValue", "Maximum"),
    ("Min", "Minimum"),
    ("MinValue", "Minimum"),
    ("SelectedIndex", "Selected"),
    ("SelectedItem", "Selected"),
    ("SelectionChanged", "SelectedChanged"),
];

/// Theme key prefixes paired with the types that may use them.
/// A prefix paired with `None` is available to every control.
///
/// ```
/// use doodle_core::PREFIXES;
///
/// assert!(PREFIXES.contains(&("Focus", None)));
/// assert!(PREFIXES.contains(&("Gauge", Some("LinearGauge"))));
/// ```
pub static PREFIXES: &[(&str, Option<&str>)] = &[
    ("Chart", Some("AreaChart")),
    ("Chart", Some("BarChart")),
    ("Chart", Some("ColumnChart")),
    ("Chart", Some("DonutChart")),
    ("Chart", Some("LineChart")),
    ("Chart", Some("PieChart")),
    ("Field", Some("ColorPicker")),
    ("Field", Some("ComboBox")),
    ("Field", Some("DatePicker")),
    ("Field", Some("MaskedInput")),
    ("Field", Some("NumericInput")),
    ("Field", Some("PromptBox")),
    ("Field", Some("TimePicker")),
    ("Focus", None),
    ("Gauge", Some("LinearGauge")),
    ("Gauge", Some("RadialGauge")),
    ("Menu", Some("ContextMenu")),
    ("Menu", Some("MenuBar")),
    ("Menu", Some("MenuItem")),
    ("Menu", Some("MenuSeparator")),
    ("State", None),
    ("Toast", Some("ToastHost")),
];
