//! Checks the shared vocabulary against Specification 1 and Artic's property groups.

mod spec;

use std::fmt::Debug;

use artic_registry::{PropertyGroup, PropertyInfo, UI_TYPES, crate_of};
use doodle::core::{NameKind, OTHER_NAMES, PREFIXES, SHARED, SharedName};
use doodle::{controls as _, theme as _};
use spec::{Spec, page};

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
    let page = page().replace("\r\n", "\n");
    let original = Spec::read(&page).unwrap();
    for (table, start, name, expected) in [
        (
            "Shared vocabulary",
            "| `Field` | `Help` |",
            "Help",
            r#"("Field", "Help", "property")"#,
        ),
        (
            "Other names",
            "| `ItemsSource` |",
            "ItemsSource",
            r#"("ItemsSource", "Items")"#,
        ),
        (
            "Theme key prefixes",
            "| `Gauge` | `RadialGauge` |",
            "RadialGauge",
            r#"("Gauge", Some("RadialGauge"))"#,
        ),
    ] {
        let row = page.lines().find(|line| line.starts_with(start)).unwrap();
        let without = page.replacen(&format!("{row}\n"), "", 1);
        let twice = page.replacen(row, &format!("{row}\n{row}"), 1);
        let extra = page.replacen(row, &format!("{row}\n{}", row.replace(name, "Extra")), 1);
        let added = Spec::read(&extra).unwrap();
        let new_row = expected.replace(name, "Extra");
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
