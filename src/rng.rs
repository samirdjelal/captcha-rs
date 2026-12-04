use rand::rngs::StdRng;
use rand::{RngCore, SeedableRng};

/// Internal RNG wrapper supporting both thread-local CSPRNG and deterministic seeds.
pub(crate) enum CaptchaRng {
    Thread,
    Seeded(Box<StdRng>),
}

impl CaptchaRng {
    #[inline]
    pub(crate) fn from_seed(seed: Option<u64>) -> Self {
        match seed {
            Some(s) => Self::Seeded(Box::new(StdRng::seed_from_u64(s))),
            None => Self::Thread,
        }
    }
}

impl RngCore for CaptchaRng {
    #[inline]
    fn next_u32(&mut self) -> u32 {
        match self {
            Self::Thread => rand::rng().next_u32(),
            Self::Seeded(r) => r.next_u32(),
        }
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        match self {
            Self::Thread => rand::rng().next_u64(),
            Self::Seeded(r) => r.next_u64(),
        }
    }

    #[inline]
    fn fill_bytes(&mut self, dest: &mut [u8]) {
        match self {
            Self::Thread => rand::rng().fill_bytes(dest),
            Self::Seeded(r) => r.fill_bytes(dest),
        }
    }
}
