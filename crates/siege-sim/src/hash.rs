//! The state hash and the scatter drawn from piece numbers, on the owner's hash kernels.

use hash_kernels::{splitmix64, unit_f32};

pub(crate) struct Hasher(u64);

impl Hasher {
    pub fn new() -> Self {
        Self(0)
    }

    pub fn word(&mut self, value: u64) {
        self.0 = splitmix64(self.0 ^ value);
    }

    pub fn real(&mut self, value: f32) {
        self.word(u64::from(value.to_bits()));
    }

    pub fn finish(self) -> u64 {
        self.0
    }
}

/// A value in `[0, 1)` fixed by `seed` and `stream`: the simulation's only scatter.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn unit(seed: u64, stream: u64) -> f32 {
    unit_f32((splitmix64(splitmix64(seed) ^ stream) >> 32) as u32)
}
