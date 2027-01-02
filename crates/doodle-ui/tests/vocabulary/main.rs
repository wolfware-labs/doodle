//! Checks the shared vocabulary against Specification 1 and Artic's property groups.

mod spec;

use std::fmt::Debug;

use artic::element::{Appearance, Identity, Interaction, Layout};
use artic_registry::{
    AttachedPropertyInfo, AttachedTarget, PropertyGroup, PropertyInfo, TypeInfo, TypeKind,
    UI_TYPES, UiType, crate_of,
};
use doodle::core::{ControlInfo, NameKind, OTHER_NAMES, PREFIXES, SHARED, SharedName, controls};
use doodle::{controls as _, theme as _};
use doodle_registration_fixture::RadialGauge;
use spec::{Spec, page, plain_page};

fn compare<T: Debug + PartialEq>(table: &str, page: &[T], code: &[T]) -> Result<(), String> {
    for (source, rows) in [("page", page), ("code", code)] {
        for (index, row) in rows.iter().enumerate() {
            if rows[..index].contains(row) {
                return Err(format!("{table}: duplicate in {source}: {row:?}"));
            }
        }
    }
    for (source, rows, other) in [("code", page, code), ("page", code, page)] {
        if let Some(row) = rows.iter().find(|row| !other.contains(row)) {
            return Err(format!("{table}: missing from {source}: {row:?}"));
        }
    }
    if page != code {
        return Err(format!("{table}: order differs from the page"));
    }
    Ok(())
}

fn check_tables(page: &Spec<'_>, code: &Spec<'_>) -> Result<(), String> {
    compare("Shared vocabulary", &page.shared, &code.shared)?;
    compare("Other names", &page.other, &code.other)?;
    compare("Theme key prefixes", &page.prefixes, &code.prefixes)
}

#[test]
fn the_three_tables_match_the_page() {
    let code = Spec {
        shared: SHARED
            .iter()
            .map(|item: &SharedName| {
                let kind = match item.kind {
                    NameKind::Property => "property",
                    NameKind::Event => "event",
                };
                (item.set, item.name, kind)
            })
            .collect(),
        other: OTHER_NAMES.to_vec(),
        prefixes: PREFIXES.to_vec(),
        ..Spec::default()
    };
    check_tables(&Spec::read(&page()).unwrap(), &code).unwrap();
}

#[test]
fn each_table_keeps_the_order_of_the_page() {
    let page = page();
    let original = Spec::read(&page).unwrap();
    for table in ["Shared vocabulary", "Other names", "Theme key prefixes"] {
        let mut reordered = Spec::read(&page).unwrap();
        match table {
            "Shared vocabulary" => reordered.shared.swap(0, 1),
            "Other names" => reordered.other.swap(0, 1),
            _ => reordered.prefixes.swap(0, 1),
        }
        assert_eq!(
            check_tables(&original, &reordered).unwrap_err(),
            format!("{table}: order differs from the page")
        );
    }
}

#[test]
fn each_table_reports_missing_extra_and_duplicate_rows_on_either_side() {
    let page = plain_page();
    let original = Spec::read(&page).unwrap();
    for (table, start, name, other, expected) in [
        (
            "Shared vocabulary",
            "| `Field` | `Help` |",
            "Help",
            "Extra",
            r#"("Field", "Help", "property")"#,
        ),
        (
            "Other names",
            "| `ItemsSource` |",
            "ItemsSource",
            "Extra",
            r#"("ItemsSource", "Items")"#,
        ),
        (
            "Theme key prefixes",
            "| `Gauge` | `RadialGauge` |",
            "RadialGauge",
            "Slider",
            r#"("Gauge", Some("RadialGauge"))"#,
        ),
    ] {
        let row = page.lines().find(|line| line.starts_with(start)).unwrap();
        let without = page.replacen(&format!("{row}\n"), "", 1);
        let twice = page.replacen(row, &format!("{row}\n{row}"), 1);
        let extra = page.replacen(row, &format!("{row}\n{}", row.replace(name, other)), 1);
        let added = Spec::read(&extra).unwrap();
        let new_row = expected.replace(name, other);
        assert_eq!(
            check_tables(&added, &original).unwrap_err(),
            format!("{table}: missing from code: {new_row}")
        );
        assert_eq!(
            check_tables(&original, &added).unwrap_err(),
            format!("{table}: missing from page: {new_row}")
        );
        for (edited, problem) in [(without, "missing from"), (twice, "duplicate in")] {
            let modified = Spec::read(&edited).unwrap();
            assert_eq!(
                check_tables(&modified, &original).unwrap_err(),
                format!("{table}: {problem} page: {expected}")
            );
            assert_eq!(
                check_tables(&original, &modified).unwrap_err(),
                format!("{table}: {problem} code: {expected}")
            );
        }
    }
}

fn check_other_names(spec: &Spec<'_>, other: &[(&str, &str)]) -> Result<(), String> {
    let canonical = |name: &str| spec.shared.iter().any(|item| item.1 == name);
    for (index, &(attempt, target)) in other.iter().enumerate() {
        if canonical(attempt) {
            return Err(format!("{attempt} is already canonical"));
        }
        if other[..index].iter().any(|&(left, _)| left == attempt) {
            return Err(format!("repeated suggestion for {attempt}"));
        }
        if !canonical(target) {
            return Err(format!("unknown target {target}"));
        }
    }
    Ok(())
}

#[test]
fn suggestions_are_unambiguous_and_point_to_shared_names() {
    let page = page();
    let spec = Spec::read(&page).unwrap();
    let check = |other: &[(&str, &str)]| check_other_names(&spec, other);
    check(OTHER_NAMES).unwrap();
    assert_eq!(
        check(&[("Maximum", "Minimum")]).unwrap_err(),
        "Maximum is already canonical"
    );
    assert_eq!(
        check(&[("Max", "Maximum"), ("Max", "Minimum")]).unwrap_err(),
        "repeated suggestion for Max"
    );
    assert_eq!(
        check(&[("Max", "Upper")]).unwrap_err(),
        "unknown target Upper"
    );
}

/// A group's sorted property names, with its set when the group was found by name.
type Group = (Option<&'static str>, Vec<&'static str>);

fn group(set: Option<&'static str>, properties: &[PropertyInfo]) -> Group {
    let mut names: Vec<_> = properties.iter().map(|property| property.name).collect();
    names.sort_unstable();
    (set, names)
}

/// Stands in for a group that `doodle-core` does not export yet.
struct NoGroup;

impl NoGroup {
    const PROPERTIES: &'static [PropertyInfo] = &[];
}

// Remove each with its exemption in `check_groups`.
type ItemsGroup = NoGroup;
type SelectedGroup = NoGroup;

/// The five groups of a module, found by name. Its glob import wins over the two names above, so a
/// group is seen as soon as the module exports it.
macro_rules! named_groups {
    ($($module:ident)::+) => {{
        use $($module)::+::*;
        [
            group(Some("Scale"), ScaleGroup::PROPERTIES),
            group(Some("Value"), ValueGroup::PROPERTIES),
            group(Some("Density"), DensityGroup::PROPERTIES),
            group(Some("Items"), ItemsGroup::PROPERTIES),
            group(Some("Selected"), SelectedGroup::PROPERTIES),
        ]
    }};
}

fn check_groups(spec: &Spec<'_>, groups: &[Group]) -> Result<(), String> {
    for set in ["Scale", "Value", "Density", "Items", "Selected"] {
        let mut expected: Vec<_> = spec
            .shared
            .iter()
            .filter(|&&(group, _, kind)| group == set && kind == "property")
            .map(|&(_, name, _)| name)
            .collect();
        expected.sort_unstable();
        let exempt = matches!(set, "Items" | "Selected");
        if expected.is_empty() {
            return Err(format!("{set} has no properties"));
        }
        let found = groups.iter().any(|(owner, names)| {
            *names == expected || (exempt && *owner == Some(set) && !names.is_empty())
        });
        match (found, exempt) {
            (true, true) => return Err(format!("{set} has a group, remove its exemption")),
            (false, false) => return Err(format!("{set} needs a group with {expected:?}")),
            _ => {}
        }
    }
    Ok(())
}

#[test]
fn only_items_and_selected_still_need_groups() {
    let page = page();
    let spec = Spec::read(&page).unwrap();
    let registered = UI_TYPES
        .iter()
        .flat_map(|info| info.groups)
        .filter(|group| crate_of(group.methods) == "doodle_core")
        .map(|info| group(None, info.properties));
    let groups: Vec<_> = named_groups!(doodle::core)
        .into_iter()
        .chain(registered)
        .collect();
    check_groups(&spec, &groups).unwrap();
}

/// The root of `doodle-core` with one group replaced by a group of another set.
mod with_items {
    pub use doodle::core::ValueGroup as ItemsGroup;
    pub use doodle::core::*;
}
mod with_selected {
    pub use doodle::core::ValueGroup as SelectedGroup;
    pub use doodle::core::*;
}

#[test]
fn an_exported_group_ends_its_exemption_even_with_wrong_properties() {
    let page = page();
    let spec = Spec::read(&page).unwrap();
    for (set, groups) in [
        ("Items", named_groups!(with_items)),
        ("Selected", named_groups!(with_selected)),
    ] {
        assert_eq!(
            check_groups(&spec, &groups).unwrap_err(),
            format!("{set} has a group, remove its exemption")
        );
    }
}

/// The groups that exist today, as the check reads them.
fn current_groups() -> Vec<Group> {
    vec![
        (Some("Scale"), vec!["Maximum", "Minimum"]),
        (Some("Value"), vec!["Value"]),
        (Some("Density"), vec!["Density"]),
    ]
}

#[test]
fn even_an_exempt_set_must_have_properties() {
    let page = page();
    let mut spec = Spec::read(&page).unwrap();
    spec.shared.retain(|&(set, _, _)| set != "Items");
    assert_eq!(
        check_groups(&spec, &current_groups()).unwrap_err(),
        "Items has no properties"
    );
}

#[test]
fn a_group_must_match_exactly_and_cannot_keep_an_exemption() {
    let page = page();
    let spec = Spec::read(&page).unwrap();
    let mut groups = current_groups();
    for name in ["Items", "Selected"] {
        groups.push((None, vec![name]));
        assert_eq!(
            check_groups(&spec, &groups).unwrap_err(),
            format!("{name} has a group, remove its exemption")
        );
        groups.pop();
    }
    for wrong in [vec!["Maximum"], vec!["Maximum", "Minimum", "Step"]] {
        groups[0].1 = wrong;
        assert_eq!(
            check_groups(&spec, &groups).unwrap_err(),
            "Scale needs a group with [\"Maximum\", \"Minimum\"]"
        );
    }
}

/// Whether the type belongs to a crate that the `doodle` library gives a path.
fn is_product(path: &str) -> bool {
    let mut paths = artic::view::crate_paths();
    doodle::xaml::add_paths(&mut paths);
    let root = paths.path_of(crate_of(path));
    root == "::doodle" || root.starts_with("::doodle::")
}

fn compare_type(spec: &Spec<'_>, ty: &TypeInfo, infos: &[&ControlInfo]) -> Vec<String> {
    let owner = ty.name;
    let Some(row) = spec.types.get(owner) else {
        return vec![format!("{owner}: missing from Control types")];
    };
    let mut differences = Vec::new();
    let mut matching = infos
        .iter()
        .filter(|info| std::ptr::eq(info.type_info(), ty));
    match (row.kind, matching.next(), matching.next()) {
        (_, _, Some(_)) => differences.push(format!("{owner}: multiple ControlInfo entries")),
        ("control", None, _) => differences.push(format!("{owner}: missing ControlInfo")),
        ("control", Some(info), _) => {
            if info.category() != row.category {
                differences.push(format!(
                    "{owner}: category {} on page, {} in code",
                    row.category,
                    info.category()
                ));
            }
        }
        (kind, Some(_), _) => {
            differences.push(format!("{owner}: {kind} has unexpected ControlInfo"))
        }
        _ => {}
    }

    let universal = [
        Layout::METHODS,
        Appearance::METHODS,
        Interaction::METHODS,
        Identity::METHODS,
    ];
    let grouped = ty
        .groups
        .iter()
        .filter(|group| !universal.contains(&group.methods))
        .flat_map(|group| group.properties);
    let code: Vec<_> = ty
        .properties
        .iter()
        .chain(grouped)
        .map(|property| ("property", property.name))
        .chain(
            ty.attached_properties
                .iter()
                .map(|property| ("property", property.name)),
        )
        .chain(ty.events.iter().map(|event| ("event", event.name)))
        .collect();
    let page: Vec<_> = spec.members_of(owner, row).collect();
    for (source, rows, target, other) in [
        ("in code", &code, "page", &page),
        ("on page", &page, "code", &code),
    ] {
        for (index, &(kind, name)) in rows.iter().enumerate() {
            if rows[..index].contains(&(kind, name)) {
                differences.push(format!("{owner}: duplicate {kind} {name} {source}"));
            } else if !other.contains(&(kind, name)) {
                differences.push(format!("{owner}: {kind} {name} missing from {target}"));
            }
        }
    }
    differences
}

#[test]
fn only_doodle_crates_supply_product_types() {
    for path in [
        "doodle::A",
        "doodle_core::B",
        "doodle_theme::C",
        "doodle_controls::charts::D",
    ] {
        assert!(is_product(path), "{path}");
    }
    for path in [
        RadialGauge::TYPE_INFO.rust_path,
        "doodle_controls_more::E",
        "artic::A",
    ] {
        assert!(!is_product(path), "{path}");
    }
}

#[test]
fn registered_types_match_the_page() {
    let page = page();
    let spec = Spec::read(&page).unwrap();
    let infos = controls();
    let mut differences = Vec::new();
    for &ty in UI_TYPES.iter() {
        if is_product(ty.rust_path) {
            differences.extend(compare_type(&spec, ty, &infos));
        }
    }
    differences.extend(compare_type(&spec, RadialGauge::TYPE_INFO, &infos));
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

fn gauge_differences(page: &str) -> Vec<String> {
    compare_type(
        &Spec::read(page).unwrap(),
        RadialGauge::TYPE_INFO,
        &controls(),
    )
}

const UNIT: &str = "| `RadialGauge` | `Unit` | one-way |\n";

fn with_gauge_event(page: &str, event: &str) -> String {
    let row = "| `Breadcrumb` | `StepPicked` |";
    page.replacen(row, &format!("| `RadialGauge` | `{event}` |\n{row}"), 1)
}

#[test]
fn a_property_missing_from_the_page_is_reported() {
    let edited = plain_page().replacen(UNIT, "", 1);
    assert_eq!(
        gauge_differences(&edited),
        ["RadialGauge: property Unit missing from page"]
    );
}

#[test]
fn an_extra_property_on_the_page_is_reported() {
    let extra = format!("{UNIT}| `RadialGauge` | `Extra` | one-way |\n");
    let edited = plain_page().replacen(UNIT, &extra, 1);
    assert_eq!(
        gauge_differences(&edited),
        ["RadialGauge: property Extra missing from code"]
    );
}

#[test]
fn a_member_can_only_be_listed_once_including_shared_sets() {
    let extra = format!("{UNIT}{UNIT}| `RadialGauge` | `Value` | one-way |\n");
    let edited = plain_page().replacen(UNIT, &extra, 1);
    assert_eq!(
        gauge_differences(&with_gauge_event(&edited, "ValueChanged")),
        [
            "RadialGauge: duplicate property Unit on page",
            "RadialGauge: duplicate property Value on page",
            "RadialGauge: duplicate event ValueChanged on page",
        ]
    );
}

#[test]
fn moving_a_property_to_events_reports_both_differences() {
    let edited = plain_page().replacen(UNIT, "", 1);
    assert_eq!(
        gauge_differences(&with_gauge_event(&edited, "Unit")),
        [
            "RadialGauge: property Unit missing from page",
            "RadialGauge: event Unit missing from code",
        ]
    );
}

#[test]
fn shared_and_direct_events_count_the_same_way() {
    let page = plain_page();
    let direct = page
        .replacen("`Scale`, `Value` | #26", "`Scale` | #26", 1)
        .replacen(
            UNIT,
            &format!("{UNIT}| `RadialGauge` | `Value` | one-way |\n"),
            1,
        );
    assert_eq!(
        gauge_differences(&direct),
        ["RadialGauge: event ValueChanged missing from page"]
    );
    let edited = with_gauge_event(&direct, "ValueChanged");
    assert!(gauge_differences(&edited).is_empty());
}

#[test]
fn the_type_category_and_role_must_match() {
    let page = plain_page();
    let row = page
        .lines()
        .find(|row| row.starts_with("| Automation | `RadialGauge` |"))
        .unwrap();
    for (replacement, problem) in [
        (
            row.replace("Automation", "Charts") + "\n",
            "RadialGauge: category Charts on page, Automation in code",
        ),
        (
            row.replace("control", "part") + "\n",
            "RadialGauge: part has unexpected ControlInfo",
        ),
    ] {
        let edited = page.replacen(&format!("{row}\n"), &replacement, 1);
        assert_eq!(gauge_differences(&edited), [problem]);
    }
}

#[test]
fn a_type_that_the_page_never_names_is_reported() {
    let page = page();
    let unlisted = TypeInfo::node("Unlisted", "doodle_controls::Unlisted", |_| false);
    assert_eq!(
        compare_type(&Spec::read(&page).unwrap(), &unlisted, &[]),
        ["Unlisted: missing from Control types"]
    );
}

#[test]
fn control_information_matches_one_descriptor() {
    let page = page();
    let spec = Spec::read(&page).unwrap();
    let gauge = RadialGauge::TYPE_INFO;
    let infos = controls();
    let info = infos
        .iter()
        .copied()
        .find(|info| std::ptr::eq(info.type_info(), gauge))
        .unwrap();
    static OTHER: TypeInfo =
        TypeInfo::node("RadialGauge", RadialGauge::TYPE_INFO.rust_path, |_| false);
    let other = ControlInfo::new(&OTHER, "Automation", "Other dial", "<Dial/>", &[], "other");
    assert_eq!(
        compare_type(&spec, gauge, &[&other]),
        ["RadialGauge: missing ControlInfo"]
    );
    assert_eq!(
        compare_type(&spec, gauge, &[info, info]),
        ["RadialGauge: multiple ControlInfo entries"]
    );
}

#[test]
fn a_configuration_can_own_an_attached_property() {
    let page = page();
    let spec = Spec::read(&page).unwrap();
    let theming = TypeInfo::node("Theming", "doodle_core::Theming", |_| false);
    assert_eq!(
        compare_type(&spec, &theming, &[]),
        ["Theming: property Density missing from code"]
    );
    static ATTACHED: [AttachedPropertyInfo; 1] = [AttachedPropertyInfo::new(
        "Density",
        "Density",
        AttachedTarget::Any,
    )];
    let attached = theming.with_attached_properties(&ATTACHED);
    assert!(compare_type(&spec, &attached, &[]).is_empty());
    static OWN: [PropertyInfo; 1] = [PropertyInfo::new("Density", "density", "Density")];
    assert_eq!(
        compare_type(&spec, &attached.with_properties(&OWN), &[]),
        ["Theming: duplicate property Density in code"]
    );
}

#[test]
fn a_part_can_be_an_artic_value_without_control_information() {
    let page = page();
    let spec = Spec::read(&page).unwrap();
    static PROPERTIES: [PropertyInfo; 3] = [
        PropertyInfo::new("From", "from", "f64"),
        PropertyInfo::new("To", "to", "f64"),
        PropertyInfo::new("Kind", "kind", "Kind"),
    ];
    let band = TypeInfo::node("GaugeBand", "doodle_controls::GaugeBand", |_| false)
        .with_kind(TypeKind::Value)
        .with_properties(&PROPERTIES);
    assert!(compare_type(&spec, &band, &[]).is_empty());
}
