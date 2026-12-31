use readers::*;
use std::hint::black_box;

fn check() {
    let data = rows();
    let expected = reference(&data);
    assert_eq!(expected.count, N);
    for name in ["derived", "closures"] {
        let columns = table(name);
        assert_eq!(
            columns
                .iter()
                .map(|c| (c.name, c.kind(), c.optional))
                .collect::<Vec<_>>(),
            [("Celsius", "number", false), ("Label", "text", false)]
        );
        let resolved = resolve("Reading", Some(columns), "Celsius", "number").unwrap();
        assert_eq!(resolved, 0);
        assert_eq!(resolve("Reading", Some(columns), "Label", "text"), Ok(1));
        let source = bind(&data, columns);
        for form in FORMS {
            assert_eq!(read(form, &data, &source), wanted(form, expected));
        }
        diagnostics(name, columns);
    }
    check_gaps();
    println!("verified {expected:?}");
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args[1] == "check" {
        return check();
    }
    let data = rows();
    let expected = reference(&data);
    let source = bind(&data, table(&args[1]));
    let form = args[2].as_str();
    let target = wanted(form, expected);
    let iterations: usize = args[3].parse().unwrap();
    let mut total_ns = 0;
    for _ in 0..iterations {
        let start = clock();
        let result = black_box(read(black_box(form), black_box(&data), black_box(&source)));
        let elapsed = clock().checked_sub(start).unwrap();
        assert!(elapsed > 0);
        total_ns += elapsed;
        assert_eq!(result, target);
    }
    println!("rows={N} iterations={iterations:02} cpu_ns={total_ns:012} {target:?}");
}
