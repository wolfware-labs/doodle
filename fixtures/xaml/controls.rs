mod probe {
    #[artic::element]
    #[derive(Debug)]
    pub struct ProbeLamp {}

    impl artic::ElementImpl for ProbeLamp {}
}

pub use probe::ProbeLamp;
