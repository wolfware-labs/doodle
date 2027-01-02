//! Read the tables of Specification 1 without following any links.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const TITLE: &str = "# Doodle Specification 1: Vocabulary";
const SHARED: &str = "## Shared vocabulary";
const CONTROLS: &str = "## Control types";
const PARTS: &str = "## Controls Artic also has";
const PROPERTIES: &str = "## Properties";
const EVENTS: &str = "## Events";
const OTHER: &str = "## Other names";
const EXCEPTIONS: &str = "## Exceptions";
const PREFIXES: &str = "## Theme key prefixes";

const SECTIONS: &[(&str, &str)] = &[
    ("## Package and XAML namespace", ""),
    (SHARED, "| Set | Name | Kind | Binding | Meaning |"),
    ("### Palette, density and look", ""),
    (CONTROLS, "| Category | Type | Kind | Shared | Issue |"),
    (PARTS, "| Control | Main Artic parts |"),
    (PROPERTIES, "| Type | Property | Binding |"),
    (EVENTS, "| Type | Event |"),
    (OTHER, "| Attempted | Canonical |"),
    (EXCEPTIONS, "| Type | Name | Reason |"),
    (PREFIXES, "| Prefix | Member |"),
    ("## Changing the vocabulary", ""),
    ("## Control checklist", ""),
];

pub fn page() -> String {
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let path = root.join("../../docs/spec/01-vocabulary.md");
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The page with plain line ends, for the tests that edit it. A Windows checkout can have others,
/// and a pattern that holds a line end would then match nothing.
pub fn plain_page() -> String {
    page().replace("\r\n", "\n")
}

#[derive(Debug)]
pub struct TypeRow<'a> {
    pub category: &'a str,
    pub kind: &'a str,
    sets: Vec<&'a str>,
    line: usize,
}

#[derive(Debug, Default)]
pub struct Spec<'a> {
    pub shared: Vec<(&'a str, &'a str, &'a str)>,
    pub other: Vec<(&'a str, &'a str)>,
    pub prefixes: Vec<(&'a str, Option<&'a str>)>,
    pub types: BTreeMap<&'a str, TypeRow<'a>>,
    pub members: Vec<(&'a str, &'a str, &'a str)>,
    pub exceptions: Vec<(usize, &'a str, &'a str, &'a str)>,
    /// Each type that a row outside Control types names, with the section and line.
    pub owners: Vec<(&'static str, usize, &'a str)>,
}

impl<'a> Spec<'a> {
    pub fn read(page: &'a str) -> Result<Self, String> {
        let mut spec = Self::default();
        let mut lines = page.lines().enumerate().peekable();
        if lines.next() != Some((0, TITLE)) {
            return Err(format!("line 1: expected {TITLE}"));
        }

        let mut headings = BTreeSet::new();
        let mut tables = BTreeSet::new();
        let mut section = (TITLE, "");
        let mut after_empty = false;
        while let Some((index, line)) = lines.next() {
            let starts_block = std::mem::replace(&mut after_empty, line.is_empty());
            if line.trim_start().starts_with('#') {
                section = *SECTIONS
                    .iter()
                    .find(|(name, _)| *name == line)
                    .ok_or_else(|| format!("line {}: unknown heading {line}", index + 1))?;
                if !headings.insert(line) {
                    return Err(format!("line {}: repeated heading {line}", index + 1));
                }
            } else if line.contains('|') {
                let (heading, columns) = section;
                if !starts_block {
                    return Err(format!(
                        "{heading}, line {}: a table needs an empty line before it",
                        index + 1
                    ));
                }
                if !tables.insert(heading) || line != columns {
                    return Err(format!(
                        "{heading}, line {}: unexpected table row {line}",
                        index + 1
                    ));
                }
                let width = columns.split('|').count() - 2;
                let separator = format!("{}|", "|---".repeat(width));
                if lines.next().map(|(_, line)| line) != Some(&separator) {
                    return Err(format!(
                        "{heading}, line {}: expected {separator}",
                        index + 2
                    ));
                }
                let mut empty = true;
                while let Some((row, text)) = lines.next_if(|(_, text)| !text.trim().is_empty()) {
                    spec.row(heading, text, row + 1).ok_or_else(|| {
                        format!("{heading}, line {}: invalid row {text}", row + 1)
                    })?;
                    empty = false;
                }
                if empty && heading != EXCEPTIONS {
                    return Err(format!("{heading}, line {}: empty table", index + 3));
                }
            } else if !line.is_empty() && !is_text(line) {
                return Err(format!(
                    "{}, line {}: unsupported line {line}",
                    section.0,
                    index + 1
                ));
            }
        }
        for &(heading, columns) in SECTIONS {
            if !headings.contains(heading) || (!columns.is_empty() && !tables.contains(heading)) {
                return Err(format!("missing heading or table {heading}"));
            }
        }
        spec.check_references()?;
        Ok(spec)
    }

    fn check_references(&self) -> Result<(), String> {
        for (owner, row) in &self.types {
            for (index, set) in row.sets.iter().enumerate() {
                if row.sets[..index].contains(set) {
                    return Err(format!(
                        "{CONTROLS}, line {}: {owner} repeats set {set}",
                        row.line
                    ));
                }
                if !self.shared.iter().any(|(known, _, _)| known == set) {
                    return Err(format!(
                        "{CONTROLS}, line {}: {owner} names unknown set {set}",
                        row.line
                    ));
                }
            }
        }
        for &(heading, line, owner) in &self.owners {
            if !self.types.contains_key(owner) {
                return Err(format!("{heading}, line {line}: unknown type {owner}"));
            }
        }
        for &(line, owner, member, _) in &self.exceptions {
            if !self
                .members_of(owner, &self.types[owner])
                .any(|(_, name)| name == member)
            {
                return Err(format!(
                    "{EXCEPTIONS}, line {line}: unknown member {owner}.{member}"
                ));
            }
        }
        Ok(())
    }

    /// The kind and name of each member, including those supplied by shared sets.
    pub fn members_of(
        &self,
        owner: &str,
        row: &TypeRow<'_>,
    ) -> impl Iterator<Item = (&'a str, &'a str)> {
        let own = self.members.iter().filter(move |&&(ty, _, _)| ty == owner);
        let shared = self
            .shared
            .iter()
            .filter(move |(set, _, _)| row.sets.contains(set));
        own.chain(shared).map(|&(_, name, kind)| (kind, name))
    }

    /// Reads the name of a type and keeps its place, so that `check_references` can look it up.
    fn owner(&mut self, heading: &'static str, cell: &'a str, line: usize) -> Option<&'a str> {
        let owner = name(cell)?;
        self.owners.push((heading, line, owner));
        Some(owner)
    }

    fn row(&mut self, heading: &'static str, text: &'a str, line: usize) -> Option<()> {
        let cells = text
            .strip_prefix('|')?
            .strip_suffix('|')?
            .split('|')
            .map(str::trim)
            .collect::<Vec<_>>();
        if cells.contains(&"") || !has_no_html(text) {
            return None;
        }
        match (heading, cells.as_slice()) {
            (SHARED, &[set, member, kind, direction, _]) => {
                let member = name(member)?;
                let expected = match (kind, member) {
                    ("event", _) => "-",
                    ("property", "Selected") => "two-way",
                    ("property", "Value") => "one-way; two-way in `Inputs`",
                    ("property", _) => "one-way",
                    _ => return None,
                };
                if direction != expected {
                    return None;
                }
                self.shared.push((name(set)?, member, kind));
            }
            (CONTROLS, &[category, owner, kind, shared, issue]) => {
                let owner = name(owner)?;
                if !matches!(
                    category,
                    "AI" | "Automation"
                        | "Charts"
                        | "Data"
                        | "Feedback"
                        | "Inputs"
                        | "Layout and navigation"
                        | "Scheduling"
                        | "Theming"
                ) || !matches!(kind, "control" | "part" | "config" | "value")
                    || issue.strip_prefix('#')?.parse::<u32>().ok()? == 0
                {
                    return None;
                }
                let sets = if shared == "-" {
                    Vec::new()
                } else {
                    names(shared)?
                };
                let row = TypeRow {
                    category,
                    kind,
                    sets,
                    line,
                };
                if self.types.insert(owner, row).is_some() {
                    return None;
                }
            }
            (PARTS, &[owners, _]) => {
                for owner in owners.split(", ") {
                    self.owner(heading, owner, line)?;
                }
            }
            (PROPERTIES, &[owner, property, "one-way" | "two-way" | "read-only"]) => {
                let owner = self.owner(heading, owner, line)?;
                self.members.push((owner, name(property)?, "property"));
            }
            (EVENTS, &[owner, event]) => {
                let owner = self.owner(heading, owner, line)?;
                self.members.push((owner, name(event)?, "event"));
            }
            (EXCEPTIONS, &[owner, member, reason]) => {
                let owner = self.owner(heading, owner, line)?;
                self.exceptions.push((line, owner, name(member)?, reason));
            }
            (OTHER, &[attempted, canonical]) => {
                self.other.push((name(attempted)?, name(canonical)?))
            }
            (PREFIXES, &[prefix, member]) => {
                let owner = match member {
                    "every control" => None,
                    _ => Some(self.owner(heading, member, line)?),
                };
                self.prefixes.push((name(prefix)?, owner));
            }
            _ => return None,
        }
        Some(())
    }
}

/// Whether the line is a paragraph or a list item that cannot hide a table. A fence, an indented
/// block and a quote start in another way, and a comment or a tag is HTML.
fn is_text(line: &str) -> bool {
    let numbered = line.split_once(". ").is_some_and(|(number, _)| {
        !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
    });
    let text = numbered
        || line.starts_with("- ")
        || line.starts_with(|c: char| c == '`' || c.is_ascii_alphabetic());
    text && has_no_html(line)
}

/// Whether every `<` of the line is inside a code span. A single backtick opens a span and the next
/// one closes it. Double or unclosed backticks, and a backslash outside a span, are refused, because
/// they can change where a span starts or ends.
fn has_no_html(line: &str) -> bool {
    let parts: Vec<_> = line.split('`').collect();
    parts.len() % 2 == 1
        && !line.contains("``")
        && parts
            .iter()
            .step_by(2)
            .all(|text| !text.contains(['<', '\\']))
}

fn name(cell: &str) -> Option<&str> {
    let word = cell.strip_prefix('`')?.strip_suffix('`')?;
    let mut bytes = word.bytes();
    (bytes.next()?.is_ascii_alphabetic() && bytes.all(|b| b.is_ascii_alphanumeric()))
        .then_some(word)
}

fn names(cell: &str) -> Option<Vec<&str>> {
    cell.split(", ").map(name).collect()
}

#[test]
fn title_headings_and_table_headers_must_match() {
    let page = plain_page();
    for (from, to) in [
        (TITLE, "# Vocabulary"),
        (CONTROLS, "## Types"),
        (SHARED, "## Shared vocabulary\n## Shared vocabulary"),
        (EVENTS, ""),
        ("## Control checklist", ""),
        ("| Prefix | Member |", "| Member | Prefix |"),
        ("|---|---|---|---|---|", "|---|---|"),
        ("| Type | Name | Reason |\n|---|---|---|", ""),
        (PROPERTIES, "## Properties\n\n| Extra |\n|---|"),
    ] {
        let edited = page.replacen(from, to, 1);
        assert!(
            Spec::read(&edited).is_err(),
            "accepted {from} changed to {to}"
        );
    }
}

#[test]
fn every_type_names_existing_shared_sets() {
    let page = plain_page();
    for owner in ["RadialGauge", "AreaChart"] {
        let (index, row) = page
            .lines()
            .enumerate()
            .find(|(_, row)| row.contains(&format!("| `{owner}` | control |")))
            .unwrap();
        let edited = page.replacen(row, &row.replace("`Scale`", "`Scael`"), 1);
        assert_eq!(
            Spec::read(&edited).unwrap_err(),
            format!(
                "{CONTROLS}, line {}: {owner} names unknown set Scael",
                index + 1
            )
        );
    }
}

#[test]
fn a_type_cannot_repeat_a_shared_set() {
    let edited = plain_page().replacen("`Scale` | #33", "`Scale`, `Scale` | #33", 1);
    let line = edited
        .lines()
        .position(|row| row.contains("`Scale`, `Scale`"))
        .unwrap()
        + 1;
    assert_eq!(
        Spec::read(&edited).err(),
        Some(format!(
            "{CONTROLS}, line {line}: AreaChart repeats set Scale"
        ))
    );
}

#[test]
fn exceptions_name_a_member_of_their_owner() {
    let page = plain_page();
    let header = "| Type | Name | Reason |\n|---|---|---|";
    let row = |owner, member| {
        page.replacen(
            header,
            &format!("{header}\n| `{owner}` | `{member}` | Local spelling |"),
            1,
        )
    };
    for (owner, member) in [
        ("RadialGauge", "Unit"),
        ("RadialGauge", "Minimum"),
        ("RadialGauge", "ValueChanged"),
        ("Breadcrumb", "StepPicked"),
    ] {
        Spec::read(&row(owner, member)).unwrap();
    }
    for (owner, member, problem) in [
        ("Unknown", "Unit", "unknown type Unknown"),
        ("GaugeBand", "Unit", "unknown member GaugeBand.Unit"),
        (
            "RadialGauge",
            "Missing",
            "unknown member RadialGauge.Missing",
        ),
    ] {
        let edited = row(owner, member);
        let line = edited
            .lines()
            .position(|s| s.ends_with("| Local spelling |"))
            .unwrap()
            + 1;
        assert_eq!(
            Spec::read(&edited).err(),
            Some(format!("{EXCEPTIONS}, line {line}: {problem}"))
        );
    }
}

#[test]
fn every_row_names_types_from_control_types() {
    let page = plain_page();
    let listed = "| Automation | `RadialGauge` | control | `Density`, `Scale`, `Value` | #26 |\n";
    let first = "| `RadialGauge` | `EndAngle` |";
    for (table, from, to, row, owner) in [
        (PROPERTIES, listed, "", first, "RadialGauge"),
        (
            PROPERTIES,
            first,
            "| `Dial` | `EndAngle` |",
            "| `Dial` |",
            "Dial",
        ),
        (
            EVENTS,
            "| `Breadcrumb` | `StepPicked` |",
            "| `Trail` | `StepPicked` |",
            "| `Trail` |",
            "Trail",
        ),
        (
            PARTS,
            "| `MenuBar`, `ContextMenu` |",
            "| `MenuBar`, `Popup` |",
            "| `MenuBar`, `Popup` |",
            "Popup",
        ),
        (
            PREFIXES,
            "| `Gauge` | `RadialGauge` |",
            "| `Gauge` | `Dial` |",
            "| `Gauge` | `Dial` |",
            "Dial",
        ),
    ] {
        let edited = page.replacen(from, to, 1);
        let line = edited
            .lines()
            .position(|line| line.starts_with(row))
            .unwrap()
            + 1;
        assert_eq!(
            Spec::read(&edited).unwrap_err(),
            format!("{table}, line {line}: unknown type {owner}")
        );
    }
}

#[test]
fn invalid_cells_and_interrupted_tables_report_the_section_and_line() {
    let page = plain_page();
    for (table, from, to) in [
        (SHARED, "`Maximum` | property", "`Maximum` | setting"),
        (
            SHARED,
            "`Density` | property | one-way",
            "`Density` | property | two-way",
        ),
        (
            SHARED,
            "`Selected` | property | two-way",
            "`Selected` | property | one-way",
        ),
        (SHARED, "one-way; two-way in `Inputs`", "one-way"),
        (
            SHARED,
            "`ValueChanged` | event | -",
            "`ValueChanged` | event | one-way",
        ),
        (CONTROLS, "| Charts | `AreaChart`", "| Plots | `AreaChart`"),
        (CONTROLS, "`AreaChart` | control", "`AreaChart` | widget"),
        (
            CONTROLS,
            "| Automation | `RadialGauge`",
            "| Plots | `RadialGauge`",
        ),
        (
            CONTROLS,
            "`RadialGauge` | control",
            "`RadialGauge` | widget",
        ),
        (CONTROLS, "| Charts | `BarChart`", "| Charts | `AreaChart`"),
        (
            CONTROLS,
            "`Density`, `Scale` | #33",
            "`Density`, Scale | #33",
        ),
        (CONTROLS, "| #33 |", "| #bad |"),
        (PARTS, "| `Slider` | [focus]", "| Slider | [focus]"),
        (PROPERTIES, "`Stacked` | one-way", "`Stacked` | sometimes"),
        (
            EVENTS,
            "| `Breadcrumb` | `StepPicked` |",
            "| `Breadcrumb` |",
        ),
        (
            OTHER,
            "| `Data` | `Items` |",
            "| `Data` | `Items` | extra |",
        ),
        (OTHER, "| `Data` | `Items` |", "| `Data` | `Items`"),
        (OTHER, "| `Data` | `Items` |", "| `Data` | `Items` `More` |"),
        (OTHER, "| `Data` | `Items` |", "| `Data` | `` |"),
        (OTHER, "| `Data` | `Items` |", "| `Data` | `1Items` |"),
        (OTHER, "| `ItemsSource` |", "\n| `ItemsSource` |"),
        (OTHER, "| `ItemsSource` |", "bad row\n| `ItemsSource` |"),
        (
            EXCEPTIONS,
            "| Type | Name | Reason |\n|---|---|---|",
            "| Type | Name | Reason |\n|---|---|---|\n| `Entry` | `Value` | |",
        ),
        (
            EXCEPTIONS,
            "| Type | Name | Reason |\n|---|---|---|",
            "| Type | Name | Reason |\n|---|---|---|\n| `Entry` | `Value` | </table> |",
        ),
        (PREFIXES, "| `Focus` | every control |", "| `Focus` | all |"),
    ] {
        let edited = page.replacen(from, to, 1);
        let message = Spec::read(&edited).unwrap_err();
        assert!(message.starts_with(&format!("{table}, line ")), "{message}");
    }
}

#[test]
fn lines_that_could_hide_a_table_are_refused() {
    let page = plain_page();
    let header = "| Attempted | Canonical |";
    let line = page.lines().position(|line| line == header).unwrap() + 1;
    for (before, problem) in [
        ("<!--\n\n", "unsupported line <!--"),
        ("<details>\n\n", "unsupported line <details>"),
        ("```\n\n", "unsupported line ```"),
        ("~~~\n\n", "unsupported line ~~~"),
        ("    code\n\n", "unsupported line     code"),
        ("> quote\n\n", "unsupported line > quote"),
        ("[name]: target\n\n", "unsupported line [name]: target"),
        (". item\n\n", "unsupported line . item"),
        (" \n", "unsupported line  "),
        ("Hidden | Table\n\n", "unexpected table row Hidden | Table"),
        ("- <!--\n\n", "unsupported line - <!--"),
        ("1. <!--\n\n", "unsupported line 1. <!--"),
        ("Text <details>\n\n", "unsupported line Text <details>"),
        ("`a` <details>\n\n", "unsupported line `a` <details>"),
        ("Text ` <details>\n\n", "unsupported line Text ` <details>"),
        (
            "Text ``a` <details>`\n\n",
            "unsupported line Text ``a` <details>`",
        ),
        (
            "Text \\` <details> `\n\n",
            "unsupported line Text \\` <details> `",
        ),
    ] {
        let edited = page.replacen(header, &format!("{before}{header}"), 1);
        assert_eq!(
            Spec::read(&edited).unwrap_err(),
            format!("{OTHER}, line {line}: {problem}")
        );
    }
    for text in ["Text", "- item"] {
        let edited = page.replacen(header, &format!("{text}\n{header}"), 1);
        assert_eq!(
            Spec::read(&edited).unwrap_err(),
            format!(
                "{OTHER}, line {}: a table needs an empty line before it",
                line + 1
            )
        );
    }
}

#[test]
fn only_exceptions_can_be_empty() {
    let page = plain_page();
    Spec::read(&page).unwrap();
    for &(heading, columns) in SECTIONS {
        if heading == EXCEPTIONS || columns.is_empty() {
            continue;
        }
        let table = page.split_once(columns).unwrap().1;
        let rows = table
            .trim_start()
            .split_once('\n')
            .unwrap()
            .1
            .split_once("\n\n")
            .unwrap()
            .0;
        let edited = page.replacen(rows, "", 1);
        let message = Spec::read(&edited).unwrap_err();
        assert!(
            message.starts_with(heading) && message.ends_with("empty table"),
            "{message}"
        );
    }
}
