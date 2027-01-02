//! Checks chart calculations through the public API.

mod chart {
    use doodle_engine::chart::Sample;

    mod reduce;
    mod series;
    mod stack;

    fn sample(x: f64, y: Option<f64>) -> Sample {
        Sample { x, y }
    }
}
