// Complete original Class-object transport. This fragment belongs only to the
// full erased runtime; Class-only metadata support has no JEV dependency.
#[derive(Clone)]
struct JavaOriginalClassToken(JavaClass<()>);

impl<T> JavaReferenceIdentity for JavaClass<T> {
    fn java_reference_identity(&self) -> *const () {
        self.original_reference_identity()
            .expect("unsupported Java Class identity: token has no verified original birth")
    }
}
impl<T> JavaHashCode for JavaClass<T> {
    fn java_hash_code_result(&self) -> Result<i32, JavaException> {
        Ok(self.java_reference_identity() as usize as i32)
    }
}
impl JavaErasedObjectBorrow for JavaClass<()> {
    fn java_erased_object_borrow(&self) -> &dyn std::any::Any {
        self
    }
}

fn java_original_class_token<B: JavaErasedObjectBorrow + ?Sized>(
    value: &B,
) -> Option<JavaClass<()>> {
    if let Some(token) = java_source_interface_projection::<JavaOriginalClassToken, B>(value) {
        return token
            .0
            .original_reference_identity()
            .map(|_| token.0.clone());
    }
    let token = java_erased_object_downcast_ref::<JavaClass<()>, B>(value)?;
    token.original_reference_identity().map(|_| token.clone())
}

pub fn java_checked_class_token_cast<M, B: JavaErasedObjectBorrow + ?Sized>(
    value: &B,
) -> Result<JavaClass<M>, JavaException> {
    if let Some(token) = java_original_class_token(value) {
        return Ok(JavaClass::from_token(&token));
    }
    let actual = java_erased_any_class_known(value.java_erased_object_borrow())
        .expect("unsupported Java Class cast: original runtime Class is unknown");
    // java.lang.Class is final. A positively known different object class is
    // sufficient; the represented T is never a Java runtime cast constraint.
    if actual.get_name() != "java.lang.Class" {
        return Err(JavaException::new(
            "ClassCastException",
            "object is not java.lang.Class",
        ));
    }
    panic!("unsupported Java Class cast: Class object has no original token adapter")
}

fn java_class_object_equals_result<B: JavaErasedObjectBorrow + ?Sized>(
    original: &JavaClass<()>,
    other: Option<&B>,
) -> Result<bool, JavaException> {
    let Some(other) = other else {
        return Ok(false);
    };
    if let Some(token) = java_original_class_token(other) {
        return Ok(original.java_reference_identity() == token.java_reference_identity());
    }
    let actual = java_erased_any_class_known(other.java_erased_object_borrow())
        .expect("unsupported Java Class.equals: original argument Class is unknown");
    if actual.get_name() != "java.lang.Class" {
        return Ok(false);
    }
    panic!("unsupported Java Class.equals: Class argument has no original token adapter")
}

fn java_class_object_text(original: &JavaClass<()>) -> JavaLogicalString {
    original.to_string().into()
}

pub fn java_class_object_header<T>(original: JavaClass<T>) -> JavaErasedValue {
    java_sync_class_object_header(original).local_view()
}

pub fn java_sync_class_object_header<T>(original: JavaClass<T>) -> JavaSyncErasedReference {
    let original = JavaClass::<()>::from_token(&original);
    original.original_reference_identity().expect(
        "unsupported Java Class erasure: metadata-only/default token has no original birth",
    );
    let equals_owner = original.clone();
    let hash_owner = original.clone();
    let text_owner = original.clone();
    let token_owner = original.clone();
    JavaSyncErasedReference::from_unprojected_source_reference(original)
        .with_java_runtime_class(JavaClass::literal("java.lang.Class"))
        .with_java_canonical_object_equals_projection(move || {
            let original = equals_owner.clone();
            Box::new(JavaCanonicalObjectEqualsOperation::from_fn(
                move |other: Option<&JavaErasedValue>| {
                    java_class_object_equals_result(&original, other)
                },
            )) as Box<dyn JavaCanonicalObjectEquals>
        })
        .with_java_canonical_object_hash_projection(move || {
            let original = hash_owner.clone();
            Box::new(JavaCanonicalObjectHashOperation::from_fn(move || {
                original.java_hash_code_result()
            })) as Box<dyn JavaCanonicalObjectHash>
        })
        .with_java_canonical_object_string_projection(move || {
            let original = text_owner.clone();
            Box::new(JavaCanonicalObjectStringOperation::from_fn(move || {
                Ok(Some(java_class_object_text(&original)))
            })) as Box<dyn JavaCanonicalObjectString>
        })
        .with_source_interface_projection::<JavaOriginalClassToken, _>(move || {
            JavaOriginalClassToken(token_owner.clone())
        })
}

impl<T> JavaObjectEquals for JavaClass<T> {
    fn java_object_equals_result(
        &self,
        other: Option<&dyn std::any::Any>,
    ) -> Result<bool, JavaException> {
        let original = JavaClass::<()>::from_token(self);
        original
            .original_reference_identity()
            .expect("unsupported Java Class.equals: receiver is metadata-only");
        java_class_object_equals_result(&original, other)
    }
}

impl<T> JavaClass<T> {
    /// Class.isInstance consumes only metadata of the existing original
    /// reference. It never creates an object, checks a Rust payload type in
    /// place of Java ancestry, or treats unknown metadata as a negative test.
    pub fn is_instance<B: JavaErasedObjectBorrow>(&self, value: Option<B>) -> bool {
        self.original_reference_identity()
            .expect("unsupported Java Class.isInstance: receiver has no original Class birth");
        let Some(value) = value else { return false; };
        let target = self.get_name();
        // No Java object is an instance of a primitive Class, including a
        // boxed value carrying the corresponding primitive payload.
        if java_runtime_class_primitive_code(&target).is_some() { return false; }
        let actual = java_erased_any_class_known(value.java_erased_object_borrow())
            .expect("unsupported Java Class.isInstance: original argument Class is unknown");
        java_runtime_class_is_assignable(&target, &actual.get_name())
            .unwrap_or_else(|error| std::panic::panic_any(error))
    }
}
