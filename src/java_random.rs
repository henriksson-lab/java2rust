/// The 48-bit state used by java.util.Random.
pub struct JavaRandomState {
    seed: u64,
}

impl JavaRandomState {
    const MULTIPLIER: u64 = 0x5deece66d;
    const ADDEND: u64 = 11;
    const MASK: u64 = (1 << 48) - 1;

    pub fn from_seed(seed: i64) -> Self {
        Self {
            seed: ((seed as u64) ^ Self::MULTIPLIER) & Self::MASK,
        }
    }

    fn next_bits(&mut self, bits: u32) -> u64 {
        self.seed = self
            .seed
            .wrapping_mul(Self::MULTIPLIER)
            .wrapping_add(Self::ADDEND)
            & Self::MASK;
        self.seed >> (48 - bits)
    }

    pub fn next_double(&mut self) -> f64 {
        let hi = self.next_bits(26);
        let lo = self.next_bits(27);
        ((hi << 27) | lo) as f64 * (1.0 / ((1u64 << 53) as f64))
    }

    pub fn math_random() -> f64 {
        use std::{
            collections::hash_map::RandomState,
            hash::BuildHasher,
            sync::{Mutex, OnceLock},
        };

        static STATE: OnceLock<Mutex<JavaRandomState>> = OnceLock::new();
        let state = STATE.get_or_init(|| {
            let seed = RandomState::new().hash_one(0_u8);
            Mutex::new(JavaRandomState::from_seed(seed as i64))
        });
        state
            .lock()
            .expect("Java random state poisoned")
            .next_double()
    }
}
