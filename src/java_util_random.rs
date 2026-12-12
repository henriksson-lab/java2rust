#[derive(Clone)]
pub struct JavaUtilRandom {
    state: std::sync::Arc<JavaRandomObjectState>,
}

struct JavaRandomObjectState {
    seed: JavaRandomState,
    gaussian: std::sync::Mutex<Option<f64>>,
}

impl JavaUtilRandom {
    pub fn new() -> Self {
        Self::new_1(JavaRandomState::default_seed())
    }

    pub fn new_0() -> Self {
        Self::new()
    }

    pub fn new_1(seed: i64) -> Self {
        Self {
            state: std::sync::Arc::new(JavaRandomObjectState {
                seed: JavaRandomState::from_seed(seed),
                gaussian: std::sync::Mutex::new(None),
            }),
        }
    }

    pub fn set_seed(&self, seed: i64) {
        let mut gaussian = self
            .state
            .gaussian
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        self.state.seed.set_seed(seed);
        *gaussian = None;
    }

    pub fn next_double(&self) -> f64 {
        self.state.seed.next_double()
    }

    pub fn next_int_result(&self, bound: i32) -> Result<i32, JavaException> {
        if bound <= 0 {
            return Err(JavaException::new(
                "IllegalArgumentException",
                "bound must be positive".to_owned(),
            ));
        }
        let mask = bound - 1;
        let mut candidate = self.state.seed.next_bits(31) as i32;
        if bound & mask == 0 {
            return Ok(((i64::from(bound) * i64::from(candidate)) >> 31) as i32);
        }
        loop {
            let result = candidate % bound;
            if candidate.wrapping_sub(result).wrapping_add(mask) >= 0 {
                return Ok(result);
            }
            candidate = self.state.seed.next_bits(31) as i32;
        }
    }

    pub fn next_gaussian(&self) -> f64 {
        let mut gaussian = self
            .state
            .gaussian
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some(value) = gaussian.take() {
            return value;
        }
        loop {
            let x = 2.0 * self.next_double() - 1.0;
            let y = 2.0 * self.next_double() - 1.0;
            let radius = x * x + y * y;
            if radius > 0.0 && radius < 1.0 {
                let factor = (-2.0 * radius.ln() / radius).sqrt();
                *gaussian = Some(y * factor);
                return x * factor;
            }
        }
    }

    pub fn java_identity_eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.state, &other.state)
    }
}

impl Default for JavaUtilRandom {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for JavaUtilRandom {
    fn eq(&self, other: &Self) -> bool {
        self.java_identity_eq(other)
    }
}

impl Eq for JavaUtilRandom {}

impl JavaReferenceIdentity for JavaUtilRandom {
    fn java_reference_identity(&self) -> *const () {
        std::sync::Arc::as_ptr(&self.state).cast()
    }
}

impl std::hash::Hash for JavaUtilRandom {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.java_reference_identity(), state);
    }
}

impl std::fmt::Display for JavaUtilRandom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "java.util.Random@{:x}",
            self.java_reference_identity() as usize as u32
        )
    }
}

impl std::fmt::Debug for JavaUtilRandom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
