mod probe {
    /// A test control that the sample app imports through `doodle::controls`.
    #[artic::element]
    #[derive(Debug)]
    pub struct ProbeLamp {}

    impl artic::ElementImpl for ProbeLamp {}
}

pub use probe::ProbeLamp;
