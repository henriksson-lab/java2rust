// Executable native reflection. The producer supplies the exact original
// binary-name catalogue and ordinary solved initialization/allocation thunks.
// Metadata-only Class tokens, Rust phantom types and spelling heuristics never
// choose an allocator. This fragment shares the actual Class/Throwable domain.

#[derive(Clone, Copy)]
pub enum JavaNativePublicNoarg {
    /// A complete original constructor inventory proves no public () ctor.
    Absent,
    /// A real public constructor exists on an abstract declaring class.
    NonInstantiable,
    /// The runtime constructor inventory itself has no complete native model.
    UnprovedLookup(&'static str),
    /// The public () declaration exists, but its native allocation is unproved.
    Unsupported(&'static str),
    /// Ordinary solved allocation followed by canonical original publication.
    Allocate(fn() -> Result<Box<dyn std::any::Any>, JavaException>),
}

pub struct JavaNativeExecutableClass {
    pub binary: &'static str,
    pub package: &'static str,
    pub nest: &'static str,
    pub is_public: bool,
    pub is_abstract: bool,
    pub initialize: fn() -> Result<(), JavaException>,
    pub public_noarg: JavaNativePublicNoarg,
}

/// Original invoking SOURCE class, supplied by the compiler at each call site.
/// A Constructor token does not retain the caller that performed its lookup.
/// The public-constructor path checks declaring-class/public-package access;
/// nest metadata is retained for separately admitted future reflection APIs.
#[derive(Clone, Copy)]
pub struct JavaNativeReflectionCaller {
    pub binary: &'static str,
    pub package: &'static str,
    pub nest: &'static str,
}

fn java_native_reflection_exact_entry(binary: &[u16]) -> &'static JavaNativeExecutableClass {
    let entry = java_native_executable_class_lookup(binary);
    if !entry.binary.encode_utf16().eq(binary.iter().copied()) {
        panic!("unsupported native reflection: executable catalogue changed binary identity");
    }
    entry
}

impl<T> JavaClass<T> {
    pub fn for_native_name_result(
        name: Option<JavaString>,
    ) -> Result<JavaClass<()>, JavaException> {
        let name = name.ok_or_else(|| {
            JavaException::from_constructor("java.lang.NullPointerException", None, None)
        })?;
        let entry = java_native_reflection_exact_entry(name.units());
        // Class.forName(String) initializes. This is the SAME state/function as
        // ordinary active uses, never a private reflection initialization cell.
        (entry.initialize)()?;
        Ok(JavaClass::<()>::literal(entry.binary))
    }

    /// Exact public zero-argument lookup. The selected frontend must prove the
    /// empty/null Class[] descriptor; another descriptor needs its own plan.
    /// Lookup itself never initializes or allocates the represented class.
    pub fn native_get_constructor(&self) -> Result<JavaNativeConstructor, JavaException> {
        self.original_reference_identity()
            .expect("unsupported native reflection: Class token has no original reference birth");
        let binary = self.get_name().encode_utf16().collect::<Vec<_>>();
        let entry = java_native_reflection_exact_entry(&binary);
        if let JavaNativePublicNoarg::UnprovedLookup(reason) = entry.public_noarg {
            panic!("unsupported native reflection constructor lookup: {reason}");
        }
        if matches!(entry.public_noarg, JavaNativePublicNoarg::Absent) {
            return Err(JavaException::from_constructor(
                "java.lang.NoSuchMethodException",
                Some(JavaString::from_units(
                    format!("{}.<init>()", entry.binary)
                        .encode_utf16()
                        .collect(),
                )),
                None,
            ));
        }
        // Each lookup is a fresh Java Constructor reference. Even an unproved
        // allocation keeps its real declaration instead of inventing absence.
        Ok(JavaNativeConstructor {
            owner: std::sync::Arc::new(JavaNativeConstructorOwner { entry }),
        })
    }
}

struct JavaNativeConstructorOwner {
    entry: &'static JavaNativeExecutableClass,
}

#[derive(Clone)]
pub struct JavaNativeConstructor {
    owner: std::sync::Arc<JavaNativeConstructorOwner>,
}
impl JavaNativeConstructor {
    pub fn java_reference_identity(&self) -> *const () {
        std::sync::Arc::as_ptr(&self.owner).cast()
    }
    pub fn same_reference(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.owner, &other.owner)
    }
    pub fn same_constructor(&self, other: &Self) -> bool {
        // The producer emits one static descriptor per original definition.
        // This finite API has exactly the public () parameter descriptor.
        std::ptr::eq(self.owner.entry, other.owner.entry)
    }
    pub fn declaring_class(&self) -> JavaClass<()> {
        JavaClass::literal(self.owner.entry.binary)
    }
    pub fn new_instance(
        &self,
        caller: JavaNativeReflectionCaller,
    ) -> Result<Box<dyn std::any::Any>, JavaException> {
        self.new_instance_with_argument_count(caller, 0)
    }

    /// Zero-parameter invocation only. A staged Java null Object[] and an empty
    /// vector both supply count zero; a single null Object supplies count one.
    /// The caller evaluates the real vector once before entering this method.
    pub fn new_instance_with_argument_count(
        &self,
        caller: JavaNativeReflectionCaller,
        argument_count: usize,
    ) -> Result<Box<dyn std::any::Any>, JavaException> {
        let entry = self.owner.entry;
        // Pinned public-ctor access: check the declaring class, not visibility
        // of enclosing classes. Same-package callers may invoke a public ctor
        // on a nonpublic nested class without being its nestmate. Access denial
        // dominates abstractness and both happen before target initialization.
        if !entry.is_public && caller.package != entry.package {
            return Err(JavaException::from_constructor(
                "java.lang.IllegalAccessException",
                Some(JavaString::from_units(
                    format!(
                        "class {} cannot access a member of class {} with modifiers \"public\"",
                        caller.binary, entry.binary,
                    )
                    .encode_utf16()
                    .collect(),
                )),
                None,
            ));
        }
        if entry.is_abstract {
            return Err(JavaException::from_constructor(
                "java.lang.InstantiationException",
                None,
                None,
            ));
        }
        // Initialization errors (first Error/EIIE or later NCDFE) escape before
        // argument checks and before the constructor-body ITE wrapper.
        (entry.initialize)()?;
        if argument_count != 0 {
            return Err(JavaException::from_constructor(
                "java.lang.IllegalArgumentException",
                Some(JavaString::from_units(
                    format!("wrong number of arguments: {argument_count} expected: 0")
                        .encode_utf16()
                        .collect(),
                )),
                None,
            ));
        }
        let allocate = match entry.public_noarg {
            JavaNativePublicNoarg::Allocate(allocate) => allocate,
            JavaNativePublicNoarg::NonInstantiable => panic!(
                "unsupported native reflection: abstract-constructor descriptor lost its abstract class"
            ),
            JavaNativePublicNoarg::UnprovedLookup(reason) => {
                panic!("unsupported native reflection constructor lookup: {reason}")
            }
            JavaNativePublicNoarg::Unsupported(reason) => {
                panic!(
                    "unsupported native reflective allocation for {}: {reason}",
                    entry.binary
                );
            }
            JavaNativePublicNoarg::Absent => {
                panic!(
                    "unsupported native reflection: public constructor receipt lost its declaration"
                );
            }
        };
        // Only a real Java completion from the ordinary constructor is wrapped.
        // Rust panics remain host failures; no unwind-to-Throwable conversion.
        allocate().map_err(|cause| {
            JavaException::from_constructor(
                "java.lang.reflect.InvocationTargetException",
                None,
                Some(cause),
            )
        })
    }
}

impl JavaReferenceIdentity for JavaNativeConstructor {
    fn java_reference_identity(&self) -> *const () {
        JavaNativeConstructor::java_reference_identity(self)
    }
}

impl JavaErasedObjectBorrow for JavaNativeConstructor {
    fn java_erased_object_borrow(&self) -> &dyn std::any::Any {
        self
    }
}

/// Object transport retains the lookup's actual Constructor owner. Creating a
/// view never creates another Constructor lookup or another reference birth.
pub fn java_native_constructor_object_header(original: JavaNativeConstructor) -> JavaErasedValue {
    java_sync_native_constructor_object_header(original).local_view()
}

pub fn java_sync_native_constructor_object_header(
    original: JavaNativeConstructor,
) -> JavaSyncErasedReference {
    JavaSyncErasedReference::from_unprojected_source_reference(original)
        .with_java_runtime_class(JavaClass::literal("java.lang.reflect.Constructor"))
}

/// Constructor<T>'s T is an erased compile-time promise, not an allocator or a
/// runtime cast constraint. Recover the exact retained constructor owner.
pub fn java_checked_native_constructor_cast<B: JavaErasedObjectBorrow + ?Sized>(
    value: &B,
) -> Result<JavaNativeConstructor, JavaException> {
    if let Some(original) = java_erased_object_downcast_ref::<JavaNativeConstructor, B>(value) {
        return Ok(original.clone());
    }
    let actual = java_erased_any_class_known(value.java_erased_object_borrow())
        .expect("unsupported Java Constructor cast: original runtime Class is unknown");
    // Constructor is final. A positively known different runtime class proves
    // this failed cast; missing Rust projection alone does not prove anything.
    if actual.get_name() != "java.lang.reflect.Constructor" {
        return Err(JavaException::new(
            "ClassCastException",
            "object is not java.lang.reflect.Constructor",
        ));
    }
    panic!("unsupported Java Constructor cast: Constructor has no retained owner adapter")
}
