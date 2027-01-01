mod probe {
    /// A test control that the sample app imports through `doodle::theme`.
    #[artic::element]
    #[derive(Debug)]
    pub struct ProbeTile {}

    impl artic::ElementImpl for ProbeTile {}
}

pub use probe::ProbeTile;
