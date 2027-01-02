//! Information and diagnostics for linked controls.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::ptr;
use std::sync::Arc;

use artic_registry::{Duplicate, Registry, TypeInfo, UI_TYPES, crate_of, linkme};

use crate::keys::{COLOR_KEYS, is_blank};
use crate::{ColorKey, key_prefix};

/// A control's documentation and theme keys, registered with
/// [`control_info!`](crate::control_info).
///
/// Every app keeps the summaries and samples from the control crates it links, even for
/// controls it never uses. Keep each sample short. If no code names a dependency, Rust
/// leaves it out of the link. Write `use my_controls as _;` to include its controls.
#[derive(Debug)]
pub struct ControlInfo {
    type_info: &'static TypeInfo,
    category: &'static str,
    summary: &'static str,
    sample: &'static str,
    color_keys: &'static [&'static ColorKey],
    module: &'static str,
}

impl ControlInfo {
    #[doc(hidden)]
    pub const fn new(
        type_info: &'static TypeInfo,
        category: &'static str,
        summary: &'static str,
        sample: &'static str,
        color_keys: &'static [&'static ColorKey],
        module: &'static str,
    ) -> Self {
        assert!(!is_blank(category), "a control needs a category");
        assert!(!is_blank(summary), "a control needs a summary");
        assert!(!is_blank(sample), "a control needs a sample");
        Self {
            type_info,
            category,
            summary,
            sample,
            color_keys,
            module,
        }
    }

    /// Artic's descriptor for the control, including its properties and events.
    pub fn type_info(&self) -> &'static TypeInfo {
        self.type_info
    }

    /// The section of the catalog where this control belongs.
    pub fn category(&self) -> &'static str {
        self.category
    }

    /// A short description of the control's purpose.
    pub fn summary(&self) -> &'static str {
        self.summary
    }

    /// The complete XAML sample as written in the source file.
    pub fn sample(&self) -> &'static str {
        self.sample
    }

    /// The color keys the control uses, in declaration order.
    pub fn color_keys(&self) -> &'static [&'static ColorKey] {
        self.color_keys
    }

    /// The Rust module that registered this information.
    pub fn module(&self) -> &'static str {
        self.module
    }
}

/// Registers a control with [`controls`]. Declare its keys with [`crate::theme_key!`].
///
/// The sample path is relative to the file containing the declaration.
/// The file must exist and contain text. The category and summary must also contain text.
///
/// Four mistakes still compile: a second entry for a control, a key listed twice, a key name that
/// another declaration uses, and a key whose prefix the control may not use (see
/// [`key_prefix`](crate::key_prefix)). To find them, assert in a test of your crate that
/// [`registration_problems`] returns an empty list, as the sample does.
///
/// ```
/// use doodle_core::{Semantic, control_info, theme_key};
///
/// #[derive(Debug, artic_macros::UiType)]
/// struct Lamp;
///
/// theme_key! {
///     /// The light when the lamp is on.
///     pub LAMP_ON: "LampOn" => Semantic::Success,
/// }
///
/// control_info! {
///     Lamp, category: "Automation", summary: "Shows the current state.",
///     sample: "samples/lamp.xaml", theme_keys: [&LAMP_ON],
/// }
///
/// let lamp = doodle_core::controls().into_iter()
///     .find(|c| c.module() == module_path!()).unwrap();
/// assert_eq!(lamp.category(), "Automation");
/// assert_eq!(lamp.summary(), "Shows the current state.");
/// assert_eq!(lamp.sample(), include_str!("samples/lamp.xaml"));
/// assert!(std::ptr::eq(lamp.color_keys()[0], &LAMP_ON));
///
/// let problems = doodle_core::registration_problems();
/// assert!(problems.is_empty(), "{problems:?}");
/// ```
///
/// A summary is required.
///
/// ```
/// # use doodle_core::control_info;
/// # #[derive(Debug, artic_macros::UiType)]
/// # struct Lamp;
/// control_info! {
///     Lamp, category: "Automation", summary: "Shows the current state.",
///     sample: "samples/lamp.xaml", theme_keys: [],
/// }
/// ```
///
/// ```compile_fail
/// # use doodle_core::control_info;
/// # #[derive(Debug, artic_macros::UiType)]
/// # struct Lamp;
/// control_info! {
///     Lamp, category: "Automation",
///     sample: "samples/lamp.xaml", theme_keys: [],
/// }
/// ```
///
/// A summary cannot be blank.
///
/// ```
/// # use doodle_core::control_info;
/// # #[derive(Debug, artic_macros::UiType)]
/// # struct Lamp;
/// control_info! {
///     Lamp, category: "Automation", summary: "Shows the current state.",
///     sample: "samples/lamp.xaml", theme_keys: [],
/// }
/// ```
///
/// ```compile_fail
/// # use doodle_core::control_info;
/// # #[derive(Debug, artic_macros::UiType)]
/// # struct Lamp;
/// control_info! {
///     Lamp, category: "Automation", summary: " ",
///     sample: "samples/lamp.xaml", theme_keys: [],
/// }
/// ```
///
/// A category cannot be blank.
///
/// ```
/// # use doodle_core::control_info;
/// # #[derive(Debug, artic_macros::UiType)]
/// # struct Lamp;
/// control_info! {
///     Lamp, category: "Automation", summary: "Shows the current state.",
///     sample: "samples/lamp.xaml", theme_keys: [],
/// }
/// ```
///
/// ```compile_fail
/// # use doodle_core::control_info;
/// # #[derive(Debug, artic_macros::UiType)]
/// # struct Lamp;
/// control_info! {
///     Lamp, category: "\u{a0}", summary: "Shows the current state.",
///     sample: "samples/lamp.xaml", theme_keys: [],
/// }
/// ```
///
/// An empty sample fails.
///
/// ```
/// # use doodle_core::control_info;
/// # #[derive(Debug, artic_macros::UiType)]
/// # struct Lamp;
/// control_info! {
///     Lamp, category: "Automation", summary: "Shows the current state.",
///     sample: "samples/lamp.xaml", theme_keys: [],
/// }
/// ```
///
/// ```compile_fail
/// # use doodle_core::control_info;
/// # #[derive(Debug, artic_macros::UiType)]
/// # struct Lamp;
/// control_info! {
///     Lamp, category: "Automation", summary: "Shows the current state.",
///     sample: "samples/empty.xaml", theme_keys: [],
/// }
/// ```
///
/// A missing file fails at the declaration.
///
/// ```
/// # use doodle_core::control_info;
/// # #[derive(Debug, artic_macros::UiType)]
/// # struct Lamp;
/// control_info! {
///     Lamp, category: "Automation", summary: "Shows the current state.",
///     sample: "samples/lamp.xaml", theme_keys: [],
/// }
/// ```
///
/// ```compile_fail
/// # use doodle_core::control_info;
/// # #[derive(Debug, artic_macros::UiType)]
/// # struct Lamp;
/// control_info! {
///     Lamp, category: "Automation", summary: "Shows the current state.",
///     sample: "samples/missing.xaml", theme_keys: [],
/// }
/// ```
#[macro_export]
macro_rules! control_info {
    ($ty:ty, category: $category:literal, summary: $summary:literal,
     sample: $sample:literal, theme_keys: [$($key:expr),* $(,)?] $(,)?) => {
        const _: () = {
            static __DOODLE_INFO: $crate::ControlInfo = $crate::ControlInfo::new(
                <$ty as $crate::__private::UiType>::TYPE_INFO,
                $category, $summary, ::core::include_str!($sample), &[$($key),*],
                ::core::module_path!(),
            );
            #[$crate::__private::linkme::distributed_slice($crate::__private::CONTROLS)]
            #[linkme(crate = $crate::__private::linkme)]
            static __DOODLE_CONTROL: &$crate::ControlInfo = &__DOODLE_INFO;
        };
    };
}

/// The declarations collected from linked crates.
#[linkme::distributed_slice]
#[linkme(crate = linkme)]
pub static CONTROLS: [&'static ControlInfo];

/// All linked controls in type name, Rust path and module order, including duplicates.
pub fn controls() -> Vec<&'static ControlInfo> {
    sorted_controls(&CONTROLS)
}

fn sorted_controls(infos: &[&'static ControlInfo]) -> Vec<&'static ControlInfo> {
    let mut controls = infos.to_vec();
    controls
        .sort_unstable_by_key(|info| (info.type_info.name, info.type_info.rust_path, info.module));
    controls
}

/// One problem with a linked declaration. Display it for the full diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrationProblem {
    crate_name: &'static str,
    owner: &'static str,
    message: Arc<str>,
}

impl RegistrationProblem {
    fn new(module: &'static str, owner: &'static str, message: impl Into<Arc<str>>) -> Self {
        Self {
            crate_name: crate_of(module),
            owner,
            message: message.into(),
        }
    }

    /// The crate that made the declaration.
    pub fn crate_name(&self) -> &'static str {
        self.crate_name
    }

    /// The control's full Rust path or the name of the color key.
    pub fn owner(&self) -> &'static str {
        self.owner
    }
}

impl fmt::Display for RegistrationProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// All registration problems in crate, owner and message order.
///
/// This includes Artic's duplicate descriptors, repeated control paths and key names, keys that
/// a control lists more than once, unregistered references and invalid key prefixes.
pub fn registration_problems() -> Vec<RegistrationProblem> {
    validate(&UI_TYPES, &CONTROLS, &COLOR_KEYS)
}

fn validate(
    types: &[&'static TypeInfo],
    infos: &[&ControlInfo],
    keys: &[&ColorKey],
) -> Vec<RegistrationProblem> {
    let mut problems = Vec::new();
    if let Err(error) = Registry::from_types(types) {
        for duplicate in error.duplicates {
            let owner = match duplicate {
                Duplicate::RustPath { path } => path,
                Duplicate::Property { owner, .. } | Duplicate::AttachedProperty { owner, .. } => {
                    owner
                }
            };
            problems.push(RegistrationProblem::new(
                owner,
                owner,
                duplicate.to_string(),
            ));
        }
    }
    check_duplicates(
        "control",
        infos
            .iter()
            .map(|info| (info.type_info.rust_path, info.module)),
        &mut problems,
    );
    check_duplicates(
        "key",
        keys.iter().map(|key| (key.name(), key.module())),
        &mut problems,
    );

    let registered_types = addresses(types);
    let registered_keys = addresses(keys);
    for info in infos {
        let owner = info.type_info.rust_path;
        let module = info.module;
        let problem = |message: String| RegistrationProblem::new(module, owner, message);
        if !registered_types.contains(&ptr::from_ref(info.type_info)) {
            problems.push(problem(format!(
                "{module} has no matching Artic registration for {owner}"
            )));
        }
        let mut listed = HashMap::<_, usize>::new();
        for &key in info.color_keys {
            let name = key.name();
            let times = listed.entry(ptr::from_ref(key)).or_default();
            *times += 1;
            if *times == 2 {
                problems.push(problem(format!(
                    "{module} lists key {name} more than once for {owner}"
                )));
            }
            if *times > 1 {
                continue;
            }
            if !registered_keys.contains(&ptr::from_ref(key)) {
                problems.push(problem(format!(
                    "{module} lists unregistered key {name} for {owner}"
                )));
            }
            if key_prefix(info.type_info.name, name).is_none() {
                problems.push(problem(format!(
                    "{module} uses key {name} with an invalid prefix for {owner}"
                )));
            }
        }
    }
    problems.sort_unstable_by(|a, b| {
        (a.crate_name, a.owner, &a.message).cmp(&(b.crate_name, b.owner, &b.message))
    });
    problems
}

fn addresses<T>(entries: &[&T]) -> HashSet<*const T> {
    entries.iter().copied().map(ptr::from_ref).collect()
}

fn check_duplicates(
    kind: &str,
    entries: impl Iterator<Item = (&'static str, &'static str)>,
    problems: &mut Vec<RegistrationProblem>,
) {
    let mut declarations = HashMap::<_, Vec<_>>::new();
    for (owner, module) in entries {
        declarations.entry(owner).or_default().push(module);
    }
    for (owner, mut modules) in declarations {
        if modules.len() < 2 {
            continue;
        }
        modules.sort_unstable();
        let message: Arc<str> = format!(
            "duplicate {kind} {owner} declared in {}",
            modules.join(", ")
        )
        .into();
        for module in modules {
            problems.push(RegistrationProblem::new(
                module,
                owner,
                Arc::clone(&message),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use artic_registry::{AttachedPropertyInfo, AttachedTarget, PropertyInfo, TypeInfo};

    use super::*;
    use crate::{ColorKey, Semantic};

    static RADIAL: TypeInfo = TypeInfo::node("RadialGauge", "dials::RadialGauge", |_| false);
    static LINEAR: TypeInfo = TypeInfo::node("LinearGauge", "bars::LinearGauge", |_| false);
    static OTHER: TypeInfo = TypeInfo::node("LinearGauge", "other::LinearGauge", |_| false);
    static NEEDLE: ColorKey = ColorKey::new("GaugeNeedle", Semantic::Accent, "Needle.", "dials");
    static GAUGE_KEYS: &[&ColorKey] = &[&NEEDLE];
    static UNUSED: ColorKey = ColorKey::new("ChartTick", Semantic::Text, "Tick.", "chart");

    const fn control(
        info: &'static TypeInfo,
        module: &'static str,
        keys: &'static [&'static ColorKey],
    ) -> ControlInfo {
        ControlInfo::new(
            info,
            "Automation",
            "Shows a reading.",
            "<Gauge/>",
            keys,
            module,
        )
    }

    #[test]
    fn the_same_name_at_another_path_and_the_same_key_on_two_controls_are_valid() {
        let radial = control(&RADIAL, "a", GAUGE_KEYS);
        let linear = control(&LINEAR, "b", GAUGE_KEYS);
        let other = control(&OTHER, "c", &[]);
        let problems = validate(
            &[&OTHER, &RADIAL, &LINEAR],
            &[&linear, &other, &radial],
            &[&NEEDLE, &UNUSED],
        );
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn controls_keep_duplicates_in_name_path_and_module_order() {
        static A: ControlInfo = control(&RADIAL, "a", &[]);
        static B: ControlInfo = control(&LINEAR, "b", &[]);
        static C: ControlInfo = control(&LINEAR, "c", &[]);
        static D: ControlInfo = control(&OTHER, "a::other", &[]);
        for entries in [[&A, &B, &C, &D], [&D, &C, &B, &A]] {
            let modules: Vec<_> = sorted_controls(&entries)
                .into_iter()
                .map(ControlInfo::module)
                .collect();
            assert_eq!(modules, ["b", "c", "a::other", "a"]);
        }
    }

    #[test]
    fn each_duplicate_names_all_declarations_even_in_the_same_crate() {
        let a = control(&RADIAL, "a::one", &[]);
        let b = control(&RADIAL, "a::two", &[]);
        let c = control(&RADIAL, "c", &[]);
        let problems = validate(&[&RADIAL], &[&c, &b, &a], &[]);
        let crates: Vec<_> = problems
            .iter()
            .map(RegistrationProblem::crate_name)
            .collect();
        assert_eq!(crates, ["a", "a", "c"]);
        for problem in problems {
            assert_eq!(
                problem.to_string(),
                "duplicate control dials::RadialGauge declared in a::one, a::two, c"
            );
        }
    }

    #[test]
    fn validation_collects_every_problem_in_crate_owner_and_message_order() {
        static BROKEN: TypeInfo = TypeInfo::node("Panel", "panels::Panel", |_| false)
            .with_properties(&[
                PropertyInfo::new("Label", "label", "String"),
                PropertyInfo::new("Label", "title", "String"),
            ])
            .with_attached_properties(&[
                AttachedPropertyInfo::new("Row", "usize", AttachedTarget::Any),
                AttachedPropertyInfo::new("Row", "usize", AttachedTarget::Any),
            ]);
        static DISPLAY: TypeInfo = TypeInfo::node("Display", "signs::Display", |_| false);
        static STALE: TypeInfo = TypeInfo::node("Display", "signs::Display", |_| false);
        static ABSENT: TypeInfo = TypeInfo::node("Lamp", "missing::Lamp", |_| false);
        static UNLINKED: ColorKey =
            ColorKey::new("GaugeNeedle", Semantic::Accent, "Needle.", "dials");
        static FIRST: ColorKey = ColorKey::new("GaugeFill", Semantic::Text, "Fill.", "a::fill");
        static LAST: ColorKey = ColorKey::new("GaugeFill", Semantic::Text, "Fill.", "z::fill");

        static BAD_KEYS: &[&ColorKey] =
            &[&NEEDLE, &UNLINKED, &UNUSED, &UNLINKED, &UNUSED, &UNLINKED];

        let good = control(&LINEAR, "gauge", GAUGE_KEYS);
        let stale = control(&STALE, "b::stale", &[]);
        let absent = control(&ABSENT, "b::lamp", &[]);
        let first = control(&RADIAL, "a::dial", BAD_KEYS);
        let last = control(&RADIAL, "z::dial", &[]);
        let mut types = [&LINEAR, &RADIAL, &BROKEN, &DISPLAY, &OTHER, &OTHER];
        let mut infos = [&good, &first, &absent, &stale, &last];
        let mut keys = [&UNUSED, &LAST, &NEEDLE, &FIRST];

        let expected = [
            (
                "a",
                "GaugeFill",
                "duplicate key GaugeFill declared in a::fill, z::fill",
            ),
            (
                "a",
                "dials::RadialGauge",
                "a::dial lists key ChartTick more than once for dials::RadialGauge",
            ),
            (
                "a",
                "dials::RadialGauge",
                "a::dial lists key GaugeNeedle more than once for dials::RadialGauge",
            ),
            (
                "a",
                "dials::RadialGauge",
                "a::dial lists unregistered key GaugeNeedle for dials::RadialGauge",
            ),
            (
                "a",
                "dials::RadialGauge",
                "a::dial uses key ChartTick with an invalid prefix for dials::RadialGauge",
            ),
            (
                "a",
                "dials::RadialGauge",
                "duplicate control dials::RadialGauge declared in a::dial, z::dial",
            ),
            (
                "b",
                "missing::Lamp",
                "b::lamp has no matching Artic registration for missing::Lamp",
            ),
            (
                "b",
                "signs::Display",
                "b::stale has no matching Artic registration for signs::Display",
            ),
            (
                "other",
                "other::LinearGauge",
                "two types are registered for the Rust path `other::LinearGauge`",
            ),
            (
                "panels",
                "panels::Panel",
                "`panels::Panel` declares the attached property `Row` twice",
            ),
            (
                "panels",
                "panels::Panel",
                "`panels::Panel` has two properties named `Label`, counting the groups it flattens",
            ),
            (
                "z",
                "GaugeFill",
                "duplicate key GaugeFill declared in a::fill, z::fill",
            ),
            (
                "z",
                "dials::RadialGauge",
                "duplicate control dials::RadialGauge declared in a::dial, z::dial",
            ),
        ];
        for _ in 0..2 {
            let problems = validate(&types, &infos, &keys);
            let rows: Vec<_> = problems
                .iter()
                .map(|p| (p.crate_name(), p.owner(), p.to_string()))
                .collect();
            assert_eq!(
                rows,
                expected.map(|(krate, owner, text)| (krate, owner, text.to_owned()))
            );
            types.reverse();
            infos.reverse();
            keys.reverse();
        }
    }
}
