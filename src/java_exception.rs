// Java exception state and logical message API. The producer selects the
// text alias and explicit formatter adapter; no scalar projection lives here.
#[derive(Clone)]
pub struct JavaException {
    class_name: &'static str,
    binary_name: &'static str,
    message: Option<JavaExceptionText>,
    cause: Option<std::boxed::Box<JavaException>>,
    // This allocation is born once per Java Throwable. Clones retain both its
    // identity and mutable suppression state; it never retains its own owner.
    suppressed: std::sync::Arc<std::sync::Mutex<Vec<JavaException>>>,
    null_callback_receiver: bool,
}

impl JavaAppendValue for JavaException {
    fn into_java_append_string(self) -> JavaUtf16 {
        JavaTextView::java_text_view(&self.to_string()).into_owned()
    }
}

impl JavaAppendValue for &JavaException {
    fn into_java_append_string(self) -> JavaUtf16 {
        JavaTextView::java_text_view(&self.to_string()).into_owned()
    }
}

impl PartialEq for JavaException {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.suppressed, &other.suppressed)
    }
}
impl Eq for JavaException {}

impl std::fmt::Debug for JavaException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Release the state loan before any formatter runs. Summarize each
        // suppressed header without recursively walking user Throwable graphs.
        let suppressed = self.get_suppressed().into_iter().flatten()
            .map(|error| (error.reference_identity(), error.class_name(), error.get_message()))
            .collect::<Vec<_>>();
        // Keep the lossless stored state available to diagnostics, together
        // with the existing Java text formatter's readable exception text.
        f.debug_struct("JavaException")
            .field("class_name", &self.class_name)
            .field("binary_name", &self.binary_name)
            .field("text", &format_args!("{}", self))
            .field("message", &self.message)
            .field("cause", &self.cause)
            .field("suppressed", &suppressed)
            .field("null_callback_receiver", &self.null_callback_receiver)
            .finish()
    }
}

impl JavaException {
    /// Identity of this native Throwable allocation, independent of text,
    /// class aliases, cause and later suppression mutations. No Java operation
    /// or payload/state lock is needed to read it.
    pub fn reference_identity(&self) -> *const () {
        std::sync::Arc::as_ptr(&self.suppressed).cast()
    }

    pub fn new(class_name: &'static str, message: impl Into<JavaExceptionText>) -> JavaException {
        JavaException::from_constructor(class_name, Some(message.into()), None)
    }

    pub fn from_constructor(
        class_name: &'static str,
        message: Option<JavaExceptionText>,
        cause: Option<JavaException>,
    ) -> JavaException {
        JavaException {
            class_name,
            binary_name: java_exception_runtime_name(class_name),
            message,
            cause: cause.map(std::boxed::Box::new),
            suppressed: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            null_callback_receiver: false,
        }
    }

    pub fn with_runtime_class(mut self, class_name: &'static str) -> JavaException {
        self.class_name = class_name;
        self.binary_name = java_exception_runtime_name(class_name);
        self
    }

    // An invoking-only callback ABI erases the Java receiver pointer. A null
    // facade therefore fails lazily; its first source invocation owns the
    // diagnostic. Never recognize this provenance by exception message text.
    pub(crate) fn __java_null_callback_receiver() -> JavaException {
        let mut error = JavaException::new("NullPointerException", "Java null receiver");
        error.null_callback_receiver = true;
        error
    }

    pub(crate) fn __java_contextualize_null_callback(
        mut self,
        message: Option<&str>,
    ) -> JavaException {
        if self.null_callback_receiver {
            if let Some(message) = message {
                self.message = Some(message.into());
            }
            // An enclosing callback must not steal a nested failure's frame.
            self.null_callback_receiver = false;
        }
        self
    }

    pub fn with_runtime_class_info(
        mut self,
        class_name: &'static str,
        binary_name: &'static str,
    ) -> JavaException {
        self.class_name = class_name;
        self.binary_name = binary_name;
        self
    }

    pub fn with_source_class(
        self,
        platform_base: &'static str,
        source_class: &'static str,
    ) -> JavaException {
        self.with_source_class_info(
            platform_base,
            source_class,
            java_exception_runtime_name(source_class),
        )
    }

    pub fn with_source_class_info(
        self,
        platform_base: &'static str,
        source_class: &'static str,
        binary_name: &'static str,
    ) -> JavaException {
        if self.class_name == platform_base
            && self.binary_name == java_exception_runtime_name(platform_base)
        {
            self.with_runtime_class_info(source_class, binary_name)
        } else {
            self
        }
    }

    pub fn from_cause_constructor(
        class_name: &'static str,
        cause: Option<JavaException>,
    ) -> JavaException {
        let message = cause.as_ref().map(JavaException::to_string);
        JavaException::from_constructor(class_name, message, cause)
    }

    pub fn with_cause(
        class_name: &'static str,
        message: impl Into<JavaExceptionText>,
        cause: JavaException,
    ) -> JavaException {
        JavaException {
            class_name,
            binary_name: java_exception_runtime_name(class_name),
            message: Some(message.into()),
            cause: Some(std::boxed::Box::new(cause)),
            suppressed: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            null_callback_receiver: false,
        }
    }

    pub fn from_display(class_name: &'static str, err: impl std::fmt::Display) -> JavaException {
        JavaException::new(class_name, err.to_string())
    }

    pub fn class_name(&self) -> &'static str {
        self.class_name
    }

    pub fn message(&self) -> &JavaExceptionText {
        static EMPTY: std::sync::OnceLock<JavaExceptionText> = std::sync::OnceLock::new();
        self.message
            .as_ref()
            .unwrap_or_else(|| EMPTY.get_or_init(Default::default))
    }

    pub fn to_string(&self) -> JavaExceptionText {
        java_exception_text_value(self.binary_name, self.get_localized_message())
    }

    pub fn is_instance(&self, class_names: &[&str]) -> bool {
        class_names
            .iter()
            .any(|name| java_exception_is_subtype(self.binary_name, name))
    }

    pub fn cause_or_self_if_instance(mut self, class_names: &[&str]) -> JavaException {
        if self
            .cause
            .as_ref()
            .is_some_and(|cause| cause.is_instance(class_names))
        {
            *self.cause.take().expect("checked Java exception cause")
        } else {
            self
        }
    }

    pub fn get_message(&self) -> Option<JavaExceptionText> {
        self.message.clone()
    }

    pub fn get_localized_message(&self) -> Option<JavaExceptionText> {
        self.get_message()
    }

    pub fn cause(&self) -> Option<&JavaException> {
        self.cause.as_deref()
    }

    pub fn get_cause(&self) -> Option<JavaException> {
        self.cause.as_deref().cloned()
    }

    pub fn add_suppressed_result(&self, exception: JavaException) -> Result<(), JavaException> {
        // Self-suppression would also create an artificial strong self-cycle.
        // Validate it before acquiring the state lock or constructing an error.
        if self == &exception {
            return Err(JavaException::new("IllegalArgumentException", "Self-suppression not permitted"));
        }
        self.suppressed.lock().expect("Java Throwable suppression mutex poisoned").push(exception);
        Ok(())
    }

    pub fn add_suppressed(&self, exception: JavaException) {
        self.add_suppressed_result(exception).unwrap_or_else(|error| std::panic::panic_any(error));
    }

    pub fn get_suppressed(&self) -> Vec<Option<JavaException>> {
        let snapshot = self.suppressed.lock().expect("Java Throwable suppression mutex poisoned").clone();
        snapshot.into_iter().map(Some).collect()
    }

    pub fn get_class(&self) -> JavaClass<()> {
        JavaClass::<()>::for_name(self.binary_name)
    }
}
