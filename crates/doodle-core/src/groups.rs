//! The scale, value and density properties that controls share.

use artic_core::property::{Affects, AttachedKey, Inheritance, Property};
use artic_macros::{UiEnum, UiProperties};

/// The ends of a numeric scale. A control decides how to draw a reversed or empty range.
///
/// Flatten the group to make `Minimum` and `Maximum` properties of the control.
/// Import [`ScaleGroupMethods`] to set both through its builder.
///
/// ```
/// use artic_macros::UiType;
/// use doodle_core::{ScaleGroup, ScaleGroupMethods};
///
/// #[derive(Debug, UiType)]
/// struct Dial {
///     #[ui(flatten)]
///     scale: ScaleGroup,
/// }
///
/// let dial = Dial::default().minimum(-10.0).maximum(10.0);
/// assert_eq!(dial.scale.minimum.get(), -10.0);
/// assert_eq!(dial.scale.maximum.get(), 10.0);
/// ```
#[derive(Debug, UiProperties)]
pub struct ScaleGroup {
    /// The start of the scale, initially 0.
    #[ui(affects = layout | render)]
    pub minimum: Property<f64>,
    /// The end of the scale, initially 100.
    #[ui(default = 100.0, affects = layout | render)]
    pub maximum: Property<f64>,
}

/// A numeric reading. The control declares its own `ValueChanged` event.
///
/// Flatten the group as for [`ScaleGroup`] and import [`ValueGroupMethods`]
/// to set the reading through the control's builder.
///
/// ```
/// use doodle_core::ValueGroup;
///
/// let reading = ValueGroup::default();
/// reading.value.set(6.4);
/// assert_eq!(reading.value.get(), 6.4);
/// ```
#[derive(Debug, UiProperties)]
pub struct ValueGroup {
    /// The reading as supplied, initially 0.
    #[ui(affects = layout | render)]
    pub value: Property<f64>,
}

/// How much space a control leaves for content and interaction.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, UiEnum)]
pub enum Density {
    /// Smaller gaps and shorter rows.
    Compact,
    /// Standard padding and row height.
    #[default]
    Comfortable,
    /// Larger targets for touch input.
    Touch,
}

static DENSITY: AttachedKey<Density> = AttachedKey::new(
    "Density",
    Affects::LAYOUT.union(Affects::RENDER),
    Inheritance::Replace,
    Density::default,
);

/// Spacing inherited from the nearest ancestor that sets it.
///
/// Flatten the group as for [`ScaleGroup`] and import [`DensityGroupMethods`]
/// to set the density through the control's builder.
///
/// ```
/// use doodle_core::{Density, DensityGroup};
///
/// let spacing = DensityGroup::default();
/// spacing.density.set("touch".parse().unwrap());
/// assert_eq!(spacing.density.get(), Density::Touch);
/// ```
#[derive(Debug, UiProperties)]
pub struct DensityGroup {
    /// A local choice overrides the inherited density. The default is [`Density::Comfortable`].
    #[ui(key = DENSITY)]
    pub density: Property<Density>,
}
