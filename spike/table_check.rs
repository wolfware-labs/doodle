use readers::*;

fn main() {
    for name in ["derived", "closures"] {
        let columns = table(name);
        assert_eq!(
            columns
                .iter()
                .map(|c| (c.name, c.kind(), c.optional))
                .collect::<Vec<_>>(),
            [("Celsius", "number", false), ("Label", "text", false)]
        );
    }
}
