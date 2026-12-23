//! Powtarzalna losowość. Generator tworzy się z (ziarno, chwila, znacznik, sól), więc wynik
//! nie zależy od kolejności ani od liczby wątków.
#[derive(Clone, Debug)]
pub struct Rng(u64);

pub fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
pub fn hash_str(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}
impl Rng {
    pub fn new(seed: u64) -> Self { Rng(mix(seed)) }
    pub fn derive(seed: u64, tick: u64, tag: &str, salt: u64) -> Self {
        Rng(mix(mix(mix(seed) ^ tick) ^ hash_str(tag)) ^ mix(salt))
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.0)
    }
    /// 0..1
    pub fn f(&mut self) -> f64 { (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64 }
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 { lo + (hi - lo) * self.f() }
    /// 0..n (n > 0)
    pub fn below(&mut self, n: usize) -> usize { ((self.next_u64() as u128 * n.max(1) as u128) >> 64) as usize }
    pub fn chance(&mut self, p: f64) -> bool { self.f() < p }
    pub fn normal(&mut self) -> f64 {
        let u = 1.0 - self.f();
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * self.f()).cos()
    }
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> Option<&'a T> {
        if v.is_empty() { None } else { Some(&v[self.below(v.len())]) }
    }
    /// Losuje indeks proporcjonalnie do wag (ujemne liczą się jak zero).
    pub fn weighted(&mut self, w: &[f64]) -> Option<usize> {
        let sum: f64 = w.iter().map(|x| x.max(0.0)).sum();
        if sum <= 0.0 { return None; }
        let mut t = self.f() * sum;
        for (i, x) in w.iter().enumerate() {
            t -= x.max(0.0);
            if t < 0.0 { return Some(i); }
        }
        w.iter().rposition(|x| *x > 0.0)
    }
}
