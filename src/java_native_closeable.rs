// The callable projection is an owning alias of the original Java reference.
// Its presence certifies java.io.Closeable. Closed ancestry independently
// proves membership for cases where the callable is not implemented.
#[derive(Clone)]
pub struct JavaNativeCloseable(std::rc::Rc<dyn Fn() -> Result<(), JavaException>>);

impl JavaNativeCloseable {
    pub fn from_checked(close: impl Fn() -> Result<(), JavaException> + 'static) -> Self {
        Self(std::rc::Rc::new(close))
    }

    pub fn close_result(&self) -> Result<(), JavaException> {
        (self.0)()
    }
}

fn java_native_closeable_projection(value: &dyn std::any::Any) -> Option<JavaNativeCloseable> {
    java_source_interface_projection::<JavaNativeCloseable, _>(value)
        .or_else(|| java_native_generated_closeable(value))
}

fn java_native_closeable_class(value: &dyn std::any::Any) -> JavaClass<()> {
    java_erased_any_class_known(value).unwrap_or_else(|| {
        panic!("unsupported Native Closeable observation: original class metadata is unavailable")
    })
}

fn java_native_closeable_membership(class: &JavaClass<()>, target: &'static str) -> bool {
    JavaClass::<()>::literal(target)
        .is_assignable_from(class)
        .unwrap_or_else(|_| {
            panic!(
                "unsupported Native Closeable observation: incomplete ancestry for {} -> {target}",
                class.get_name(),
            )
        })
}

pub fn java_native_closeable_instanceof(
    value: Option<&dyn std::any::Any>,
    target: &'static str,
) -> bool {
    let Some(value) = value else {
        return false;
    };
    if target == "java.io.Closeable"
        && java_source_interface_projection_type_test::<JavaNativeCloseable, _>(value) == Some(true)
    {
        return true;
    }
    java_native_closeable_membership(&java_native_closeable_class(value), target)
}

pub fn java_native_retain_closeable_result(
    value: Option<&dyn std::any::Any>,
    target: &'static str,
) -> Result<JavaNativeCloseable, JavaException> {
    let value = value
        .ok_or_else(|| JavaException::from_open_cause_constructor("NullPointerException", None))?;
    if target == "java.io.Closeable" {
        if let Some(view) = java_native_closeable_projection(value) {
            return Ok(view);
        }
    }
    let class = java_native_closeable_class(value);
    if !java_native_closeable_membership(&class, target) {
        return Err(JavaException::new(
            "ClassCastException",
            format!("cannot cast {} to {target}", class.get_name()),
        ));
    }
    let view = java_native_closeable_projection(value).unwrap_or_else(|| {
        panic!(
            "unsupported Native Closeable invocation: {} has no compiled owning close()",
            class.get_name(),
        )
    });
    Ok(view)
}
