// Reference-preserving Number views. Native wrappers retain their primitive
// payload and class separately; source providers retain the original owner.
// Allocation-domain adaptation never copies a mutable source payload.
#[derive(Debug, Clone, Copy)]
pub enum JavaNumericPayload {
    Byte(i8),
    Short(i16),
    Integer(i32),
    Long(i64),
    Float(f32),
    Double(f64),
}

impl JavaNumericPayload {
    pub fn java_numeric_text(self) -> String {
        match self {
            Self::Byte(value) => value.to_string(),
            Self::Short(value) => value.to_string(),
            Self::Integer(value) => value.to_string(),
            Self::Long(value) => value.to_string(),
            Self::Float(value) => java_float_to_string(value),
            Self::Double(value) => java_double_to_string(value),
        }
    }
    pub fn class_name(self) -> &'static str {
        match self {
            Self::Byte(_) => "java.lang.Byte",
            Self::Short(_) => "java.lang.Short",
            Self::Integer(_) => "java.lang.Integer",
            Self::Long(_) => "java.lang.Long",
            Self::Float(_) => "java.lang.Float",
            Self::Double(_) => "java.lang.Double",
        }
    }
    pub fn int_value(self) -> i32 {
        match self {
            Self::Byte(v) => v as i32,
            Self::Short(v) => v as i32,
            Self::Integer(v) => v,
            Self::Long(v) => v as i32,
            Self::Float(v) => v as i32,
            Self::Double(v) => v as i32,
        }
    }
    pub fn long_value(self) -> i64 {
        match self {
            Self::Byte(v) => v as i64,
            Self::Short(v) => v as i64,
            Self::Integer(v) => v as i64,
            Self::Long(v) => v,
            Self::Float(v) => v as i64,
            Self::Double(v) => v as i64,
        }
    }
    pub fn float_value(self) -> f32 {
        match self {
            Self::Byte(v) => v as f32,
            Self::Short(v) => v as f32,
            Self::Integer(v) => v as f32,
            Self::Long(v) => v as f32,
            Self::Float(v) => v,
            Self::Double(v) => v as f32,
        }
    }
    pub fn double_value(self) -> f64 {
        match self {
            Self::Byte(v) => v as f64,
            Self::Short(v) => v as f64,
            Self::Integer(v) => v as f64,
            Self::Long(v) => v as f64,
            Self::Float(v) => v as f64,
            Self::Double(v) => v,
        }
    }
    fn float_bits(value: f32) -> u32 {
        if value.is_nan() {
            0x7fc00000
        } else {
            value.to_bits()
        }
    }
    fn double_bits(value: f64) -> u64 {
        if value.is_nan() {
            0x7ff8000000000000
        } else {
            value.to_bits()
        }
    }
    pub fn java_equals(self, other: Self) -> bool {
        match (self, other) {
            (Self::Byte(a), Self::Byte(b)) => a == b,
            (Self::Short(a), Self::Short(b)) => a == b,
            (Self::Integer(a), Self::Integer(b)) => a == b,
            (Self::Long(a), Self::Long(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => Self::float_bits(a) == Self::float_bits(b),
            (Self::Double(a), Self::Double(b)) => Self::double_bits(a) == Self::double_bits(b),
            _ => false,
        }
    }
    pub fn java_hash(self) -> i32 {
        match self {
            Self::Byte(v) => v as i32,
            Self::Short(v) => v as i32,
            Self::Integer(v) => v,
            Self::Long(v) => (v as u64 ^ ((v as u64) >> 32)) as i32,
            Self::Float(v) => Self::float_bits(v) as i32,
            Self::Double(v) => {
                let bits = Self::double_bits(v);
                (bits ^ (bits >> 32)) as i32
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct JavaBoxedNumber(std::sync::Arc<JavaNumericPayload>);

impl JavaBoxedNumber {
    // Explicit constructors always allocate. valueOf uses the required caches;
    // floating wrappers deliberately have no cache.
    pub fn new(payload: JavaNumericPayload) -> Self {
        Self(std::sync::Arc::new(payload))
    }
    pub fn value_of(payload: JavaNumericPayload) -> Self {
        macro_rules! cached {
            ($value:expr, $variant:ident) => {{
                static CACHE: std::sync::OnceLock<[JavaBoxedNumber; 256]> =
                    std::sync::OnceLock::new();
                let value = $value;
                if (-128..=127).contains(&value) {
                    return CACHE.get_or_init(|| {
                        std::array::from_fn(|i| {
                            Self::new(JavaNumericPayload::$variant((i as i32 - 128) as _))
                        })
                    })[(value as i32 + 128) as usize]
                        .clone();
                }
            }};
        }
        match payload {
            JavaNumericPayload::Byte(v) => cached!(v, Byte),
            JavaNumericPayload::Short(v) => cached!(v, Short),
            JavaNumericPayload::Integer(v) => cached!(v, Integer),
            JavaNumericPayload::Long(v) => cached!(v, Long),
            JavaNumericPayload::Float(_) | JavaNumericPayload::Double(_) => {}
        }
        Self::new(payload)
    }
    pub fn payload(&self) -> JavaNumericPayload {
        *self.0
    }
    pub fn java_equals(&self, other: &Self) -> bool {
        self.payload().java_equals(other.payload())
    }
    pub fn java_hash(&self) -> i32 {
        self.payload().java_hash()
    }
}
impl JavaReferenceIdentity for JavaBoxedNumber {
    fn java_reference_identity(&self) -> *const () {
        std::sync::Arc::as_ptr(&self.0).cast()
    }
}

// Providers implement the actual source overrides, including checked effects.
// Number's inherited byte/short implementations dispatch through intValue.
// A source override replaces these defaults through ordinary virtual dispatch.
pub trait JavaNumberAccess: JavaReferenceIdentity + 'static {
    fn int_value_result(&self) -> Result<i32, JavaException>;
    fn long_value_result(&self) -> Result<i64, JavaException>;
    fn float_value_result(&self) -> Result<f32, JavaException>;
    fn double_value_result(&self) -> Result<f64, JavaException>;
    fn byte_value_result(&self) -> Result<i8, JavaException> {
        self.int_value_result().map(|value| value as i8)
    }
    fn short_value_result(&self) -> Result<i16, JavaException> {
        self.int_value_result().map(|value| value as i16)
    }
    fn number_class(&self) -> JavaClass<()>;
    fn number_original_reference(&self) -> Box<dyn std::any::Any>;
    /// Borrow the same terminal original header exposed by the owned
    /// projection. This must never lend a temporary clone or a payload guard,
    /// and copying a Number view must not invoke Java numeric conversions.
    fn number_original_reference_borrow(&self) -> &dyn std::any::Any;
}
impl JavaNumberAccess for JavaBoxedNumber {
    fn int_value_result(&self) -> Result<i32, JavaException> {
        Ok(self.payload().int_value())
    }
    fn long_value_result(&self) -> Result<i64, JavaException> {
        Ok(self.payload().long_value())
    }
    fn float_value_result(&self) -> Result<f32, JavaException> {
        Ok(self.payload().float_value())
    }
    fn double_value_result(&self) -> Result<f64, JavaException> {
        Ok(self.payload().double_value())
    }
    fn number_class(&self) -> JavaClass<()> {
        JavaClass::literal(self.payload().class_name())
    }
    fn number_original_reference(&self) -> Box<dyn std::any::Any> {
        Box::new(self.clone())
    }
    fn number_original_reference_borrow(&self) -> &dyn std::any::Any { self }
}

#[derive(Clone)]
pub struct JavaLocalNumber(std::rc::Rc<dyn JavaNumberAccess>);
#[derive(Clone)]
pub struct JavaSyncNumber(std::sync::Arc<dyn JavaNumberAccess + ::std::marker::Send + ::std::marker::Sync>);

impl JavaLocalNumber {
    pub fn from_source<T: JavaNumberAccess>(source: T) -> Self {
        Self(std::rc::Rc::new(source))
    }
}
impl JavaSyncNumber {
    pub fn from_source<T: JavaNumberAccess + ::std::marker::Send + ::std::marker::Sync>(source: T) -> Self {
        Self(std::sync::Arc::new(source))
    }
}
macro_rules! java_number_view {
    ($view:ty) => {
        impl JavaReferenceIdentity for $view {
            fn java_reference_identity(&self) -> *const () {
                self.0.as_ref().java_reference_identity()
            }
        }
        impl JavaNumberAccess for $view {
            fn int_value_result(&self) -> Result<i32, JavaException> {
                self.0.int_value_result()
            }
            fn long_value_result(&self) -> Result<i64, JavaException> {
                self.0.long_value_result()
            }
            fn float_value_result(&self) -> Result<f32, JavaException> {
                self.0.float_value_result()
            }
            fn double_value_result(&self) -> Result<f64, JavaException> {
                self.0.double_value_result()
            }
            fn byte_value_result(&self) -> Result<i8, JavaException> {
                self.0.byte_value_result()
            }
            fn short_value_result(&self) -> Result<i16, JavaException> {
                self.0.short_value_result()
            }
            fn number_class(&self) -> JavaClass<()> {
                self.0.number_class()
            }
            fn number_original_reference(&self) -> Box<dyn std::any::Any> {
                self.0.number_original_reference()
            }
            fn number_original_reference_borrow(&self) -> &dyn std::any::Any {
                self.0.number_original_reference_borrow()
            }
        }
        impl From<JavaBoxedNumber> for $view {
            fn from(value: JavaBoxedNumber) -> Self {
                Self::from_source(value)
            }
        }
    };
}
java_number_view!(JavaLocalNumber);
java_number_view!(JavaSyncNumber);
impl From<JavaSyncNumber> for JavaLocalNumber {
    fn from(value: JavaSyncNumber) -> Self {
        Self::from_source(value)
    }
}

// Distinct nominal wrappers keep Object downcasts honest: Rust's TypeId must
// distinguish Long from Double even though their immutable headers share the
// tagged payload implementation. Cloning any view retains the same header.
#[derive(Debug, Clone)]
pub struct JavaBoxedByte(JavaBoxedNumber);
#[derive(Debug, Clone)]
pub struct JavaBoxedShort(JavaBoxedNumber);
#[derive(Debug, Clone)]
pub struct JavaBoxedInteger(JavaBoxedNumber);
#[derive(Debug, Clone)]
pub struct JavaBoxedLong(JavaBoxedNumber);
#[derive(Debug, Clone)]
pub struct JavaBoxedFloat(JavaBoxedNumber);
#[derive(Debug, Clone)]
pub struct JavaBoxedDouble(JavaBoxedNumber);

macro_rules! java_boxed_numeric_reference {
    ($name:ident, $primitive:ty, $variant:ident) => {
        impl $name {
            pub fn new(value: $primitive) -> Self {
                Self(JavaBoxedNumber::new(JavaNumericPayload::$variant(value)))
            }
            pub fn value_of(value: $primitive) -> Self {
                Self(JavaBoxedNumber::value_of(JavaNumericPayload::$variant(value)))
            }
            pub fn primitive_value(&self) -> $primitive {
                match self.0.payload() {
                    JavaNumericPayload::$variant(value) => value,
                    _ => unreachable!("numeric wrapper header has another class"),
                }
            }
            pub fn java_numeric_text(&self) -> String { self.0.payload().java_numeric_text() }
            pub fn boxed_reference(&self) -> &JavaBoxedNumber { &self.0 }
            pub fn into_boxed_reference(self) -> JavaBoxedNumber { self.0 }
            pub fn try_from_boxed_reference(value: JavaBoxedNumber) -> Result<Self, JavaException> {
                if matches!(value.payload(), JavaNumericPayload::$variant(_)) {
                    Ok(Self(value))
                } else {
                    Err(JavaException::new("ClassCastException", concat!("cannot cast numeric reference to java.lang.", stringify!($variant)).to_owned()))
                }
            }
            pub fn try_from_number<T: JavaNumberAccess + ?Sized>(value: &T) -> Result<Self, JavaException> {
                let original = value.number_original_reference();
                match original.downcast::<Self>() {
                    Ok(value) => Ok(*value),
                    Err(original) => match original.downcast::<JavaBoxedNumber>() {
                        Ok(value) => Self::try_from_boxed_reference(*value),
                        Err(_) => Err(JavaException::new("ClassCastException", concat!("cannot cast Number to java.lang.", stringify!($variant)).to_owned())),
                    },
                }
            }
            pub fn java_equals_object(&self, other: Option<&dyn std::any::Any>) -> bool {
                let Some(other) = other else { return false; };
                if let Some(other) = other.downcast_ref::<Self>() {
                    self.0.java_equals(&other.0)
                } else if let Some(other) = other.downcast_ref::<JavaBoxedNumber>() {
                    self.0.java_equals(other)
                } else if let Some(other) = other.downcast_ref::<JavaLocalNumber>() {
                    let original = other.number_original_reference();
                    self.java_equals_object(Some(original.as_ref()))
                } else if let Some(other) = other.downcast_ref::<JavaSyncNumber>() {
                    let original = other.number_original_reference();
                    self.java_equals_object(Some(original.as_ref()))
                } else { false }
            }
            pub fn java_hash(&self) -> i32 { self.0.java_hash() }
        }
        impl JavaReferenceIdentity for $name {
            fn java_reference_identity(&self) -> *const () { self.0.java_reference_identity() }
        }
        impl JavaNumberAccess for $name {
            fn int_value_result(&self) -> Result<i32, JavaException> { self.0.int_value_result() }
            fn long_value_result(&self) -> Result<i64, JavaException> { self.0.long_value_result() }
            fn float_value_result(&self) -> Result<f32, JavaException> { self.0.float_value_result() }
            fn double_value_result(&self) -> Result<f64, JavaException> { self.0.double_value_result() }
            fn number_class(&self) -> JavaClass<()> { self.0.number_class() }
            fn number_original_reference(&self) -> Box<dyn std::any::Any> { Box::new(self.clone()) }
            fn number_original_reference_borrow(&self) -> &dyn std::any::Any { self }
        }
        impl PartialEq for $name {
            fn eq(&self, other: &Self) -> bool { self.0.java_equals(&other.0) }
        }
        impl Eq for $name {}
        impl JavaMapKey for $name {
            fn java_map_key_eq(&self, other: &Self) -> bool { self.0.java_equals(&other.0) }
            fn java_map_key_identity_eq(&self, other: &Self) -> bool {
                self.java_reference_identity() == other.java_reference_identity()
            }
        }
        impl std::hash::Hash for $name {
            fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
                std::hash::Hash::hash(&self.java_hash(), state);
            }
        }
        impl From<$name> for JavaLocalNumber {
            fn from(value: $name) -> Self { Self::from_source(value) }
        }
        impl From<$name> for JavaSyncNumber {
            fn from(value: $name) -> Self { Self::from_source(value) }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.java_numeric_text())
            }
        }
        impl JavaAppendValue for $name {
            fn into_java_append_string(self) -> JavaUtf16 { self.java_numeric_text().into() }
        }
        impl JavaAppendValue for &$name {
            fn into_java_append_string(self) -> JavaUtf16 { self.java_numeric_text().into() }
        }
    };
}
java_boxed_numeric_reference!(JavaBoxedByte, i8, Byte);
java_boxed_numeric_reference!(JavaBoxedShort, i16, Short);
java_boxed_numeric_reference!(JavaBoxedInteger, i32, Integer);
java_boxed_numeric_reference!(JavaBoxedLong, i64, Long);
java_boxed_numeric_reference!(JavaBoxedFloat, f32, Float);
java_boxed_numeric_reference!(JavaBoxedDouble, f64, Double);

impl PartialOrd for JavaBoxedDouble {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for JavaBoxedDouble {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let left = self.primitive_value();
        let right = other.primitive_value();
        match left.partial_cmp(&right) {
            Some(ordering @ (std::cmp::Ordering::Less | std::cmp::Ordering::Greater)) => ordering,
            _ => {
                // Java compares canonical NaN and signed-zero bits as signed longs.
                let left = JavaNumericPayload::double_bits(left) as i64;
                let right = JavaNumericPayload::double_bits(right) as i64;
                left.cmp(&right)
            }
        }
    }
}
