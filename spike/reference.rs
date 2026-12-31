pub struct Reading {
    celsius: f64,
    label: String,
}
include!("readers/src/fixture.rs");

fn main() {
    let mut data = rows();
    let expected = reference(&data);
    assert_eq!(expected.count, N);
    match std::env::args().nth(1).as_deref() {
        Some("drop") => {
            data.pop();
        }
        Some("byte") => data[1].label.push('!'),
        None => (),
        _ => panic!("unknown fault"),
    }
    assert_eq!(reference(&data), expected);
    println!("{expected:?}");
}
