//! Radix-2 convolution for impulse responses and Bluestein transforms for exact loop lengths.
use std::f64::consts::{PI, TAU};
#[derive(Clone, Copy, Debug, Default)]
pub struct C(pub f64, pub f64);
impl C {
    pub fn polar(r: f64, t: f64) -> Self {
        Self(r * t.cos(), r * t.sin())
    }
    pub fn abs(self) -> f64 {
        self.0.hypot(self.1)
    }
    pub fn arg(self) -> f64 {
        self.1.atan2(self.0)
    }
    pub fn conj(self) -> Self {
        Self(self.0, -self.1)
    }
}
impl std::ops::Mul for C {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        Self(self.0 * b.0 - self.1 * b.1, self.0 * b.1 + self.1 * b.0)
    }
}
impl std::ops::Mul<f64> for C {
    type Output = Self;
    fn mul(self, b: f64) -> Self {
        Self(self.0 * b, self.1 * b)
    }
}
impl std::ops::Add for C {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self(self.0 + b.0, self.1 + b.1)
    }
}
fn fft(x: &mut [C], inv: bool) {
    let n = x.len();
    let mut j = 0;
    for i in 1..n {
        let mut b = n / 2;
        while j & b != 0 {
            j ^= b;
            b >>= 1
        }
        j ^= b;
        if i < j {
            x.swap(i, j)
        }
    }
    let mut k = 2;
    while k <= n {
        let step = C::polar(1., if inv { TAU } else { -TAU } / k as f64);
        for block in x.chunks_exact_mut(k) {
            let (a, b) = block.split_at_mut(k / 2);
            let mut w = C(1., 0.);
            for (u, v) in a.iter_mut().zip(b) {
                let t = *v * w;
                *v = C(u.0 - t.0, u.1 - t.1);
                *u = *u + t;
                w = w * step
            }
        }
        k *= 2
    }
    if inv {
        for v in x {
            *v = *v * (1. / n as f64)
        }
    }
}
fn product(mut a: Vec<C>, mut b: Vec<C>) -> Vec<C> {
    fft(&mut a, false);
    fft(&mut b, false);
    for (u, v) in a.iter_mut().zip(b) {
        *u = *u * v
    }
    fft(&mut a, true);
    a
}
pub fn convolve(a: &[f64], b: &[f64]) -> Vec<f64> {
    let n = a.len() + b.len() - 1;
    let pad = |x: &[f64]| {
        let mut v = vec![C::default(); n.next_power_of_two()];
        for (v, &s) in v.iter_mut().zip(x) {
            v.0 = s
        }
        v
    };
    product(pad(a), pad(b))
        .into_iter()
        .take(n)
        .map(|v| v.0)
        .collect()
}
pub fn transform(x: &[C], inverse: bool) -> Vec<C> {
    let n = x.len();
    let m = (2 * n - 1).next_power_of_two();
    let mut a = vec![C::default(); m];
    let mut b = a.clone();
    for (i, &v) in x.iter().enumerate() {
        let c = C::polar(
            1.,
            (if inverse { PI } else { -PI }) * (i as f64).powi(2) / n as f64,
        );
        a[i] = v * c;
        b[i] = c.conj();
        if i > 0 {
            b[m - i] = b[i]
        }
    }
    let scale = if inverse { 1. / n as f64 } else { 1. };
    product(a, b.clone())
        .into_iter()
        .zip(b)
        .take(n)
        .map(|(z, c)| z * c.conj() * scale)
        .collect()
}
