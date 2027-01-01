# Reading item fields

Use `#[derive(Record)]` for [#54](https://github.com/wolfware-labs/doodle/issues/54). The derive gives a grid a list of columns even when there are no rows. It should list only the fields marked `pub`, and `#[record(skip)]` should leave out a public one. A chart can look up a field named in a view. Keep the trait public so an app can supply the same table by hand. A type from another crate needs a local wrapper, and the list then holds the wrapper. The experiment built its manual table without the trait and did not try a wrapper.

For [#49](https://github.com/wolfware-labs/doodle/issues/49), resolve the name and kind when the list or field name changes. Read a run of numbers into a reusable slice of `Option<f64>`. Blocks of 256 used **38% fewer user instructions** than a dynamic call for each number in all eight comparisons. CPU times overlapped and showed no clear gain. Keep single reads for individual cells and borrow text from the row. The measurements cover field access alone. They do not predict frame times or establish an optimal block size.

## What an app writes

These examples illustrate how an app could use the two approaches in [#22](https://github.com/wolfware-labs/doodle/issues/22). Both views use the same list.

```xml
<d:DataGrid Items="{Binding Readings}"/>
<d:LineChart Items="{Binding Readings}" YField="Celsius"/>
```

The derive takes five lines for the type and one to give its table to the reader.

```rust
#[derive(Record)]
pub struct Reading {
    pub celsius: f64,
    pub label: String,
}

let source = bind(&data, Reading::columns());
```

Closures take the same four lines for the struct, plus these five lines. A view needs Rust to supply the table. The compiler checks the field access inside each closure. The app still writes the column names as strings.

```rust
let columns = [
    Column::number("Celsius", |r: &Reading| Some(r.celsius)),
    Column::text("Label", |r: &Reading| &r.label),
];
let source = bind(&data, &columns);
```

That is **8 lines with the derive and 11 with closures**, including the view. The count omits imports, blank lines, the input data and common view model code. The prototype selects a static table in Rust and verifies the order of its columns. Successful reads use field names supplied in Rust. The error cases also read `YField` from a literal chart tag. The experiment does not compile XAML or run a binding engine.

## What the reader sees

Both tables expose Celsius as a required number and Label as required text, in that order. The prototype's source stores one number getter and one text getter over a borrowed slice. The dynamic calls go through a `&dyn Source`, whose methods hide the Rust type of the rows. This is the prototype's reader, not the interface for #49. That one also needs the row count, the list of columns, the name of the item type, changes, several fields at once, and text that is missing or formatted. The experiment did not use an observable list.

```rust
pub type Number<T> = fn(&T) -> Option<f64>;
pub type Text<T> = for<'a> fn(&'a T) -> &'a str;

pub trait Source {
    fn number(&self, index: usize) -> Option<f64>;
    fn block(&self, start: usize, out: &mut [Option<f64>]);
    fn text(&self, index: usize) -> &str;
}
```

The lifetime on the text getter ties the result to the row. A getter cannot return a reference to a temporary string. The block reader loops over a slice of concrete rows and calls the typed getter for each one. Only the call that fills the block crosses the dynamic boundary.

| Field | What the experiment covered | What remains for #54 |
|---|---|---|
| Numbers | Both tables read `f64`. A separate check preserved zero, NaN and both infinities through single and block reads. | Convert other primitives for charts. Format wide integers from the original value in grids. For example, 9,007,199,254,740,993 rounds to 9,007,199,254,740,992 in `f64`. |
| Text | Borrowed `String` contents, including empty and multibyte labels | Keep missing text distinct from an empty string. |
| Optional values | A separate numeric fixture kept `None` in its original slot. The derive accepts only bare `f64` and `String`. | Mark optional columns. Show missing values as gaps or blank cells. |
| Dates and times | Neither table has a date or time getter. A local `struct Date(i32);` would need a new getter kind. | Use the date crate that [#62](https://github.com/wolfware-labs/doodle/issues/62) will choose. |
| Nested values | The derive rejects unknown types. A closure could expose `&r.address.city` under a flat name. This case was not measured. | Keep dotted paths out of lookup. |
| Which fields are listed | The prototype lists every named field, and has no way to leave one out. | List only the fields marked `pub`. Ship `#[record(skip)]` with the first version. Keep a field that is not listed out of lookup, suggestions and error text. |

## Wrong fields

The same messages came from Rust name lookup and a literal view attribute with either table. The final case omits the table entirely.

```text
Unknown Reading.Celcius. Did you mean Celsius? Fields: Celsius, Label
Unknown Reading.celsius. Did you mean Celsius? Fields: Celsius, Label
Reading.Label is text, expected number. Fields: Celsius, Label
Unknown Reading.Other. Fields: Celsius, Label
Reading.Celsius has no field table
```

The prototype rejects duplicate names. It matches names exactly. For a suggestion, it considers names of equal byte length with at most one differing byte after ignoring ASCII case. In #49, cache a failed resolution too. Report it once per control and name, and leave the control visible. A list whose items have no table must still work with templates. The prototype receives its table from Rust code, so how a source made from any list finds the table of its item type is still open for #54. [#80](https://github.com/wolfware-labs/doodle/issues/80) covers build-time checks in views.

Misspelling the Rust member inside a closure fails before the app runs. Rust 1.99.1 printed this diagnostic.

```text
error[E0609]: no field `celcius` on type `&Reading`
 --> typo.rs:9:60
  |
9 |     let _ = Column::number("Celsius", |r: &Reading| Some(r.celcius));
  |                                                            ^^^^^^^ unknown field
  |
help: a field with a similar name exists
  |
9 -     let _ = Column::number("Celsius", |r: &Reading| Some(r.celcius));
9 +     let _ = Column::number("Celsius", |r: &Reading| Some(r.celsius));
```

## Reading 100,000 rows

The measured sources are in [`spike/`](https://github.com/wolfware-labs/doodle/tree/0324034753917be73dfd1cd98ed0ee0fd751ae62/spike) at prototype commit `0324034753917be73dfd1cd98ed0ee0fd751ae62`. The prototype has its own Cargo workspace.

All results use an Intel Core i9-11950H with 8 cores and 16 hardware threads, Ubuntu 26.04.1 LTS, Linux 7.0.0-48-generic x86_64, Rust 1.99.1 (58cf8f9c3), LLVM 23.1.1 and Cargo's default release profile. The host was busy. **CPU times are provisional.** Load is the one-minute system load sampled during and at the end of each run.

Each row below covers four passes of 30 scans in one thread. Each pass has its own zero-iteration run with the same setup and output format. The primary metric is user instructions per row from `perf stat -e instructions:u`, subtracting that zero run and dividing by 3,000,000. Thread CPU time is in microseconds per 100,000 rows. The clock surrounds just the scan. Each triple shows **first measured pass / warm minimum / warm median**. The first pass follows validation and the plain-loop controls. No disk cache was cleared.

| Read | Table | Instructions per row | CPU µs per scan | Load |
|---|---|---:|---:|---:|
| Direct number | Derived | 1.377 / 1.377 / 1.377 | 134 / 110 / 115 | 91.0 to 96.2 |
| Direct number | Closures | 1.377 / 1.377 / 1.377 | 127 / 129 / 146 | 91.0 to 96.2 |
| Typed getter | Derived | 14.002 / 14.002 / 14.002 | 296 / 298 / 306 | 91.0 to 96.2 |
| Typed getter | Closures | 14.002 / 14.001 / 14.002 | 328 / 293 / 336 | 91.0 to 96.2 |
| Dynamic number | Derived | 25.002 / 25.002 / 25.002 | 425 / 313 / 333 | 91.0 to 96.2 |
| Dynamic number | Closures | 25.002 / 25.002 / 25.002 | 319 / 326 / 383 | 91.0 to 96.2 |
| Block of 256 | Derived | 15.491 / 15.491 / 15.491 | 360 / 271 / 311 | 91.0 to 96.2 |
| Block of 256 | Closures | 15.491 / 15.491 / 15.491 | 339 / 341 / 351 | 91.0 to 96.2 |
| Direct text | Derived | 91.989 / 91.988 / 91.989 | 1,101 / 951 / 998 | 91.0 to 96.2 |
| Direct text | Closures | 91.988 / 91.988 / 91.989 | 974 / 975 / 987 | 91.0 to 96.2 |
| Borrowed text through source | Derived | 106.048 / 106.047 / 106.047 | 1,119 / 1,072 / 1,181 | 91.0 to 93.2 |
| Borrowed text through source | Closures | 106.048 / 106.047 / 106.047 | 1,250 / 1,110 / 1,132 | 91.0 to 96.2 |

The direct loops ignore the table. Eight preliminary direct number passes of 30 scans each at load 96.2 spanned 4,130,718 to 4,132,029 net instructions per pass. The largest difference between the two tables' warm medians was 592 instructions per pass, inside that 1,311-instruction spread. Of 24 individual pairs, 23 fell within that spread. The fourth pair of typed reads differed by 2,781 instructions. Inspection of the release binary showed both tables pointing to the same two getter addresses. There is no basis for ranking the tables by read speed.

The block loop used 391 dynamic calls, including a final slice of 160, versus 100,000 calls for single reads. The instruction saving survived every change of order. CPU times overlapped. The 38% figure applies to instructions for this numeric loop.

### Checks and allocations

Row `i` holds `((i * 37) % 997) as f64 - 480.0`. Every seventeenth label starting at zero is empty. The rest contain `水 °C ` followed by the row index. Every scan checked its count and either the sum **1,796,604** or the order-sensitive byte checksum **4,118,276,892,020,803,772**. Removing a row and adding one byte to a label each failed the reference check. Inputs and results passed through `black_box`. Text figures include the same checksum loop.

One separate single-threaded release run on the same machine at load 122.8 counted allocation, zeroed allocation and reallocation calls through the system allocator after setup. Forcing an owned copy per row gave **94,117** calls, one per nonempty label. Both direct and borrowed reads gave **zero** calls on each table with the same count and checksum. Timing used a binary without the counter.

## Rebuilding 50 item types

On the same machine and release profile, one Cargo job rebuilt only the item crate three times per method. Each round started with a different method. Cargo reported every dependency fresh and the item crate rebuilt each time. Each binary read both fields of 50 distinct types, checked 50 labels and summed the numbers to 1,275.

| Method | First rebuild, CPU seconds | Next two | Warm median | Load |
|---|---:|---:|---:|---:|
| Direct fields | 0.34 | 0.32, 0.33 | 0.325 | 114.6 to 122.5 |
| Derive | 0.65 | 0.59, 0.63 | 0.61 | 114.6 to 122.5 |
| Closures | 0.59 | 0.59, 0.59 | 0.59 | 114.6 to 122.5 |

These provisional times sum user and system CPU for Cargo and its children. The separate macro crate took **2.34 CPU seconds** in one provisional build at load 102.0 to 103.6 with syn 3.0.10, quote 1.0.47 and their dependencies already built.

The table shows the cost after an edit to the item types. For these 50 types the derive added 0.285 CPU seconds over direct fields on the warm median. The manual table added 0.265, so most of that cost comes from having a table at all. The warm samples of the two overlapped. A clean build with the derive also compiles the macro crate once, the 2.34 CPU seconds above, and closures do not need it. It compiles syn and quote too when nothing else in the app uses them. The experiment did not time those two. Each type has two fields, and the build leaves out the source reader that #49 adds for each item type. I would accept both costs for automatic column discovery and one place to declare each field. Keep the trait public for projections and wrappers.
