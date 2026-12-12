/// The 48-bit state used by java.util.Random.
pub struct JavaRandomState {
    seed: std::sync::atomic::AtomicU64,
}

impl JavaRandomState {
    const MULTIPLIER: u64 = 0x5deece66d;
    const ADDEND: u64 = 11;
    const MASK: u64 = (1 << 48) - 1;

    pub fn from_seed(seed: i64) -> Self {
        Self {
            seed: std::sync::atomic::AtomicU64::new(Self::initial_scramble(seed)),
        }
    }

    fn initial_scramble(seed: i64) -> u64 {
        ((seed as u64) ^ Self::MULTIPLIER) & Self::MASK
    }

    fn advance(seed: u64) -> u64 {
        seed.wrapping_mul(Self::MULTIPLIER)
            .wrapping_add(Self::ADDEND)
            & Self::MASK
    }

    fn set_seed(&self, seed: i64) {
        self.seed.store(
            Self::initial_scramble(seed),
            std::sync::atomic::Ordering::SeqCst,
        );
    }

    fn next_bits(&self, bits: u32) -> u64 {
        use std::sync::atomic::Ordering::SeqCst;

        let previous = self
            .seed
            .fetch_update(SeqCst, SeqCst, |seed| Some(Self::advance(seed)))
            .expect("Random state update never rejects");
        Self::advance(previous) >> (48 - bits)
    }

    pub fn next_double(&self) -> f64 {
        let hi = self.next_bits(26);
        let lo = self.next_bits(27);
        ((hi << 27) | lo) as f64 * (1.0 / ((1u64 << 53) as f64))
    }

    fn default_seed() -> i64 {
        use std::{
            sync::{
                OnceLock,
                atomic::{AtomicU64, Ordering::SeqCst},
            },
            time::Instant,
        };

        static SEED_UNIQUIFIER: AtomicU64 = AtomicU64::new(8_682_522_807_148_012);
        static START: OnceLock<Instant> = OnceLock::new();
        let advance = |seed: u64| seed.wrapping_mul(1_181_783_497_276_652_981);
        let previous = SEED_UNIQUIFIER
            .fetch_update(SeqCst, SeqCst, |seed| Some(advance(seed)))
            .expect("Random seed uniquifier update never rejects");
        let timer = START.get_or_init(Instant::now).elapsed().as_nanos() as u64;
        (advance(previous) ^ timer) as i64
    }

    pub fn math_random() -> f64 {
        static STATE: std::sync::OnceLock<JavaRandomState> = std::sync::OnceLock::new();
        STATE
            .get_or_init(|| Self::from_seed(Self::default_seed()))
            .next_double()
    }
}
