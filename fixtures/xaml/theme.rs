mod probe {
    #[artic::element]
    #[derive(Debug)]
    pub struct ProbeTile {}

    impl artic::ElementImpl for ProbeTile {}
}

pub use probe::ProbeTile;
