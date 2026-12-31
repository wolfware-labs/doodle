include!("columns.rs");

struct Reading {
    celsius: f64,
    label: String,
}

fn main() {
    let _ = Column::number("Celsius", |r: &Reading| Some(r.celcius));
}
