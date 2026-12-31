use std::hint::black_box;

pub const N: usize = 100_000;

pub fn rows() -> Vec<Reading> {
    (0..N)
        .map(|i| Reading {
            celsius: ((i * 37) % 997) as f64 - 480.0,
            label: if i % 17 == 0 {
                String::new()
            } else {
                format!("水 °C {i}")
            },
        })
        .collect()
}

pub fn append(mut hash: u64, text: &str) -> u64 {
    hash = hash.rotate_left(13) ^ text.len() as u64;
    for &byte in text.as_bytes() {
        hash = hash.wrapping_mul(257).wrapping_add(u64::from(byte));
    }
    hash
}

#[derive(Debug, PartialEq, Clone, Copy, Default)]
pub struct ResultSet {
    pub count: usize,
    pub sum: f64,
    pub hash: u64,
}

pub fn reference(rows: &[Reading]) -> ResultSet {
    let mut result = ResultSet::default();
    for row in rows {
        result.count += 1;
        result.sum += row.celsius;
        result.hash = append(result.hash, &row.label);
    }
    black_box(result)
}
