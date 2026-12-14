#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quota {
    pub used: u64,
    pub max: u64,
}

impl Quota {
    #[must_use]
    pub fn share(self) -> f32 {
        match self.max {
            0 => 0.0,
            max => (self.used as f64 / max as f64).min(1.0) as f32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Storage {
    Pooled(Quota),
    Split { base: Quota, drive: Quota },
}
