#[cfg(feature = "derived")]
use record_derive::Record;
use std::hint::black_box;
#[cfg(any(feature = "derived", feature = "closures"))]
include!("../../columns.rs");

macro_rules! items {
    ($($item:ident),*) => {
        $(
            #[cfg_attr(feature = "derived", derive(Record))]
            struct $item {
                celsius: f64,
                label: String,
            }
        )*
        fn exercise() -> (usize, f64, usize) {
            let (mut types, mut sum, mut labels) = (0usize, 0.0, 0usize);
            $({
                types += 1;
                let row = black_box($item {
                    celsius: types as f64,
                    label: stringify!($item).to_owned(),
                });
                #[cfg(feature = "plain")]
                let pair = (Some(row.celsius), row.label.as_str());
                #[cfg(feature = "derived")]
                let table = black_box($item::columns());
                #[cfg(feature = "closures")]
                let table = {
                    const COLUMNS: &[Column<$item>] = &[
                        Column::number("Celsius", |r: &$item| Some(r.celsius)),
                        Column::text("Label", |r: &$item| &r.label),
                    ];
                    black_box(COLUMNS)
                };
                #[cfg(any(feature = "derived", feature = "closures"))]
                let pair = {
                    let Getter::Number(number) = table[0].getter else { panic!() };
                    let Getter::Text(text) = table[1].getter else { panic!() };
                    (number(&row), text(&row))
                };
                let (number, text) = black_box(pair);
                sum += number.unwrap();
                labels += usize::from(text == stringify!($item));
            })*
            (types, sum, labels)
        }
    }
}

items!(
    Row1, Row2, Row3, Row4, Row5, Row6, Row7, Row8, Row9, Row10, Row11, Row12, Row13, Row14, Row15,
    Row16, Row17, Row18, Row19, Row20, Row21, Row22, Row23, Row24, Row25, Row26, Row27, Row28,
    Row29, Row30, Row31, Row32, Row33, Row34, Row35, Row36, Row37, Row38, Row39, Row40, Row41,
    Row42, Row43, Row44, Row45, Row46, Row47, Row48, Row49, Row50
);

fn main() {
    let (types, sum, labels) = exercise();
    assert_eq!((types, sum, labels), (50, 1275.0, 50));
    println!("types={types} sum={sum} labels={labels}");
}
