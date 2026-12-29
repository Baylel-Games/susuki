//! Development-only audio authoring. The engine consumes finished banks.
pub mod audio;
pub mod design;
pub mod dsp;
pub mod onnx;
pub mod recipe;
pub mod showcase;
pub mod sources;
pub mod synth;
pub mod tiny;

pub const RATE: usize = 44100;
pub const MAX: usize = RATE * 60;
pub type Audio = Vec<f64>;

/// SplitMix64 for repeatable sound design. Each layer owns its stream.
pub struct Noise(pub u64);
impl Noise {
    pub fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }
    pub fn normal(&mut self) -> f64 {
        (-2. * (1. - self.unit()).ln()).sqrt() * (std::f64::consts::TAU * self.unit()).cos()
    }
}
pub mod fft;
