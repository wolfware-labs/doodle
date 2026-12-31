use record_derive::Record;
include!("../../columns.rs");

#[derive(Record)]
pub struct Reading {
    pub celsius: f64,
    pub label: String,
}
include!("fixture.rs");

pub fn table(name: &str) -> &'static [Column<Reading>] {
    const COLUMNS: &[Column<Reading>] = &[
        Column::number("Celsius", |r: &Reading| Some(r.celsius)),
        Column::text("Label", |r: &Reading| &r.label),
    ];
    match name {
        "derived" => Reading::columns(),
        "closures" => COLUMNS,
        _ => panic!("unknown table"),
    }
}

pub fn resolve<T>(
    item: &str,
    columns: Option<&[Column<T>]>,
    field: &str,
    kind: &str,
) -> Result<usize, String> {
    let columns = columns.ok_or_else(|| format!("{item}.{field} has no field table"))?;
    for (i, c) in columns.iter().enumerate() {
        if columns[..i].iter().any(|prev| prev.name == c.name) {
            return Err(format!("{item}.{} is duplicated", c.name));
        }
    }
    let names = || {
        columns
            .iter()
            .map(|c| c.name)
            .collect::<Vec<_>>()
            .join(", ")
    };
    if let Some(i) = columns.iter().position(|c| c.name == field) {
        let actual = columns[i].kind();
        if actual != kind {
            return Err(format!(
                "{item}.{field} is {actual}, expected {kind}. Fields: {}",
                names()
            ));
        }
        return Ok(i);
    }
    let near = columns
        .iter()
        .filter(|c| c.name.len() == field.len())
        .map(|c| {
            (
                c.name
                    .bytes()
                    .zip(field.bytes())
                    .filter(|(a, b)| !a.eq_ignore_ascii_case(b))
                    .count(),
                c.name,
            )
        })
        .min();
    let hint = match near {
        Some((0..=1, name)) => format!(" Did you mean {name}?"),
        _ => String::new(),
    };
    Err(format!("Unknown {item}.{field}.{hint} Fields: {}", names()))
}

pub fn diagnostics(name: &str, columns: &[Column<Reading>]) {
    let duplicate = [
        Column::number("Celsius", |_: &Reading| None),
        Column::text("Celsius", |_| ""),
    ];
    assert!(resolve("Reading", Some(&duplicate), "Celsius", "number").is_err());
    for (field, message) in [
        (
            "Celcius",
            "Unknown Reading.Celcius. Did you mean Celsius? Fields: Celsius, Label",
        ),
        (
            "celsius",
            "Unknown Reading.celsius. Did you mean Celsius? Fields: Celsius, Label",
        ),
        (
            "Label",
            "Reading.Label is text, expected number. Fields: Celsius, Label",
        ),
        ("Other", "Unknown Reading.Other. Fields: Celsius, Label"),
        ("Celsius", "Reading.Celsius has no field table"),
    ] {
        let table = (field != "Celsius").then_some(columns);
        let view = format!(r#"<d:LineChart YField="{field}"/>"#);
        let literal = view
            .strip_prefix(r#"<d:LineChart YField=""#)
            .unwrap()
            .strip_suffix(r#""/>"#)
            .unwrap();
        for (input, key) in [("Rust", field), ("view", literal)] {
            let error = resolve("Reading", table, key, "number").unwrap_err();
            assert_eq!(error, message);
            println!("{name} {input} {error}");
        }
    }
}

pub trait Source {
    fn number(&self, index: usize) -> Option<f64>;
    fn block(&self, start: usize, out: &mut [Option<f64>]);
    fn text(&self, index: usize) -> &str;
}

pub struct Bound<'a, T> {
    rows: &'a [T],
    number: Number<T>,
    text: Text<T>,
}

impl<T> Source for Bound<'_, T> {
    fn number(&self, index: usize) -> Option<f64> {
        (self.number)(&self.rows[index])
    }
    fn block(&self, start: usize, out: &mut [Option<f64>]) {
        let rows = &self.rows[start..start + out.len()];
        for (slot, row) in out.iter_mut().zip(rows) {
            *slot = (self.number)(row);
        }
    }
    fn text(&self, index: usize) -> &str {
        (self.text)(&self.rows[index])
    }
}

pub fn bind<'a>(rows: &'a [Reading], columns: &[Column<Reading>]) -> Bound<'a, Reading> {
    let field = resolve("Reading", Some(columns), "Celsius", "number").unwrap();
    let label = resolve("Reading", Some(columns), "Label", "text").unwrap();
    let Getter::Number(number) = columns[field].getter else {
        unreachable!()
    };
    let Getter::Text(text) = columns[label].getter else {
        unreachable!()
    };
    Bound { rows, number, text }
}

pub fn check_gaps() {
    let values = [
        None,
        Some(0.),
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(f64::NEG_INFINITY),
        Some(3.),
    ];
    let source = Bound {
        rows: &values,
        number: |x| *x,
        text: |_| "",
    };
    let mut buf = [Some(1.); 6];
    source.block(0, &mut buf);
    for (i, value) in values.into_iter().enumerate() {
        assert_eq!(value.map(f64::to_bits), buf[i].map(f64::to_bits));
        assert_eq!(value.map(f64::to_bits), source.number(i).map(f64::to_bits));
    }
    let data = rows();
    let source = bind(&data, table("derived"));
    let mut tail = [None; 256];
    source.block(N - 160, &mut tail[..160]);
    assert!(
        tail[..160]
            .iter()
            .zip(&data[N - 160..])
            .all(|(a, r)| *a == Some(r.celsius))
    );
    assert_eq!(tail[160], None);
    assert_eq!(source.text(0), "");
    assert_eq!(source.text(1).as_ptr(), data[1].label.as_ptr());
}

pub const FORMS: [&str; 6] = ["plain", "typed", "cell", "block", "text", "borrow"];

pub fn wanted(form: &str, mut expected: ResultSet) -> ResultSet {
    match form {
        "text" | "borrow" => expected.sum = 0.,
        "plain" | "typed" | "cell" | "block" => expected.hash = 0,
        _ => panic!("unknown form"),
    }
    expected
}

pub fn read(form: &str, rows: &[Reading], bound: &Bound<'_, Reading>) -> ResultSet {
    let source = black_box(bound as &dyn Source);
    let mut result = ResultSet::default();
    match form {
        "plain" => {
            for row in rows {
                result.count += 1;
                result.sum += row.celsius;
            }
        }
        "typed" => {
            let get = black_box(bound.number);
            for row in rows {
                result.count += 1;
                if let Some(x) = get(row) {
                    result.sum += x;
                }
            }
        }
        "cell" => {
            for i in 0..rows.len() {
                result.count += 1;
                if let Some(x) = source.number(i) {
                    result.sum += x;
                }
            }
        }
        "block" => {
            let mut buf = [None; 256];
            for (i, chunk) in rows.chunks(256).enumerate() {
                let out = &mut buf[..chunk.len()];
                source.block(i * 256, out);
                for slot in out {
                    result.count += 1;
                    if let Some(x) = *slot {
                        result.sum += x;
                    }
                }
            }
        }
        "text" => {
            for row in rows {
                result.count += 1;
                result.hash = append(result.hash, &row.label);
            }
        }
        "borrow" => {
            for i in 0..rows.len() {
                result.count += 1;
                result.hash = append(result.hash, source.text(i));
            }
        }
        _ => panic!("unknown form"),
    }
    result
}

pub fn clock() -> u64 {
    let mut ts = libc::timespec::default();
    assert_eq!(
        unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) },
        0
    );
    assert!(ts.tv_sec >= 0 && (0..1_000_000_000).contains(&ts.tv_nsec));
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}
