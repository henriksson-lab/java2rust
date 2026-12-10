// Executable public instance method lookup over a compiled Native catalogue.
// The initial catalogue admits final SOURCE classes with void, zero-arg
// targets. Lookup never initializes the declaring class or retains a receiver.

pub struct JavaNativePublicMethod {
    pub binary: &'static str,
    pub package: &'static str,
    pub declaring_class_is_public: bool,
    pub name: &'static str,
    pub invoke: fn(&dyn std::any::Any) -> Option<Result<(), JavaException>>,
}

pub enum JavaNativePublicMethodLookup {
    Found(&'static JavaNativePublicMethod),
    Absent,
}

#[derive(Debug, PartialEq, Eq)]
pub enum JavaNativePublicMethodRegistrationError {
    MissingFinalClass,
    InvalidMethod,
    OwnerAlreadyRegistered,
}

fn java_native_linked_public_close_methods() -> &'static std::sync::Mutex<
    std::collections::BTreeMap<&'static str, &'static JavaNativePublicMethod>,
> {
    static METHODS: std::sync::OnceLock<
        std::sync::Mutex<std::collections::BTreeMap<&'static str, &'static JavaNativePublicMethod>>,
    > = std::sync::OnceLock::new();
    METHODS.get_or_init(Default::default)
}

impl JavaNativePublicMethod {
    /// Publish this executable public close() of an independently linked
    /// Native class. The exact final Class is a deployment input.
    pub fn register<T>(
        &'static self,
        class: &JavaClass<T>,
    ) -> Result<(), JavaNativePublicMethodRegistrationError> {
        java_native_register_public_close(class, self)
    }
}

fn java_native_register_public_close<T>(
    class: &JavaClass<T>,
    method: &'static JavaNativePublicMethod,
) -> Result<(), JavaNativePublicMethodRegistrationError> {
    use JavaNativePublicMethodRegistrationError as Error;
    let binary = class.get_name();
    if class.original_reference_identity().is_none()
        || !java_runtime_class_is_final(&binary)
        || !java_runtime_class_ancestry_complete(&binary)
    {
        return Err(Error::MissingFinalClass);
    }
    let package = binary.rsplit_once('.').map_or("", |(package, _)| package);
    if method.binary != binary || method.package != package || method.name != "close" {
        return Err(Error::InvalidMethod);
    }
    let name = "close".encode_utf16().collect::<Vec<_>>();
    if java_native_public_noarg_method_lookup(&binary, &name).is_some() {
        return Err(Error::OwnerAlreadyRegistered);
    }
    let mut methods = java_native_linked_public_close_methods()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    match methods.entry(method.binary) {
        std::collections::btree_map::Entry::Vacant(slot) => {
            slot.insert(method);
            Ok(())
        }
        std::collections::btree_map::Entry::Occupied(slot) if std::ptr::eq(*slot.get(), method) => {
            Ok(())
        }
        std::collections::btree_map::Entry::Occupied(_) => Err(Error::OwnerAlreadyRegistered),
    }
}

fn java_native_linked_public_close(
    binary: &str,
    name: &[u16],
) -> Option<JavaNativePublicMethodLookup> {
    if !"close".encode_utf16().eq(name.iter().copied()) {
        return None;
    }
    java_native_linked_public_close_methods()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(binary)
        .copied()
        .map(JavaNativePublicMethodLookup::Found)
}

#[derive(Clone)]
pub struct JavaNativeMethod(std::sync::Arc<&'static JavaNativePublicMethod>);

impl JavaNativeMethod {
    pub fn get_name(&self) -> JavaString {
        JavaString::intern_literal(self.0.name)
    }

    pub fn invoke_result(
        &self,
        receiver: Option<&dyn std::any::Any>,
        caller_binary: &str,
        caller_package: &str,
    ) -> Result<Option<Box<dyn std::any::Any>>, JavaException> {
        let receiver = receiver.ok_or_else(|| {
            JavaException::from_open_cause_constructor("NullPointerException", None)
        })?;
        let method = self.0.as_ref();
        if !method.declaring_class_is_public && caller_package != method.package {
            return Err(JavaException::from_open_cause_constructor(
                "IllegalAccessException",
                Some(JavaString::fresh(format!(
                    "class {caller_binary} cannot access a member of class {} with modifiers \"public\"",
                    method.binary,
                ))),
            ));
        }
        let outcome = match (method.invoke)(receiver) {
            Some(outcome) => outcome,
            None => {
                if java_erased_any_class_known(receiver)
                    .is_some_and(|class| class.get_name() != method.binary)
                {
                    // Executable entries are admitted only for final classes.
                    return Err(JavaException::new(
                        "IllegalArgumentException",
                        "object is not an instance of declaring class",
                    ));
                }
                panic!(
                    "unsupported Native reflective invocation: {}.{}() has no compatible retained receiver",
                    method.binary, method.name,
                );
            }
        };
        outcome.map_err(|cause| {
            JavaException::from_constructor("InvocationTargetException", None, Some(cause))
        })?;
        Ok(None)
    }
}

impl JavaReferenceIdentity for JavaNativeMethod {
    fn java_reference_identity(&self) -> *const () {
        std::sync::Arc::as_ptr(&self.0).cast()
    }
}

pub fn java_native_get_public_noarg_method_result<T>(
    class: &JavaClass<T>,
    name: Option<JavaString>,
) -> Result<JavaNativeMethod, JavaException> {
    let name = name
        .ok_or_else(|| JavaException::from_open_cause_constructor("NullPointerException", None))?;
    let binary = class.get_name();
    if class.original_reference_identity().is_none() {
        panic!("unsupported Native public method lookup: {binary} has no original Class identity");
    }
    let Some(lookup) = java_native_public_noarg_method_lookup(&binary, name.units())
        .or_else(|| java_native_linked_public_close(&binary, name.units()))
    else {
        panic!(
            "unsupported Native public method lookup for {}.{}()",
            binary,
            String::from_utf16_lossy(name.units()),
        );
    };
    match lookup {
        JavaNativePublicMethodLookup::Found(method) => {
            Ok(JavaNativeMethod(std::sync::Arc::new(method)))
        }
        JavaNativePublicMethodLookup::Absent => {
            let message = binary
                .encode_utf16()
                .chain(".".encode_utf16())
                .chain(name.units().iter().copied())
                .chain("()".encode_utf16())
                .collect();
            Err(JavaException::from_open_cause_constructor(
                "NoSuchMethodException",
                Some(JavaString::from_units(message)),
            ))
        }
    }
}
