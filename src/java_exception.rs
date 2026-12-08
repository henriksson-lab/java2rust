// Java exception state and logical message API. The producer selects the
// text alias and explicit formatter adapter; no scalar projection lives here.
// An exported completion may retain a proven synchronized SOURCE header.
// Keep this cap outside the embedded native base/shared suppression state:
// owner -> base -> owner would otherwise form an immediate retention cycle.
/// Java virtual text operations on the retained original Throwable owner.
/// The result channel distinguishes a Java null String from a missing native
/// dispatch endpoint and from a thrown Java exception.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaThrowableTextOperation {
    ToString,
    GetLocalizedMessage,
    GetMessage,
}

/// A dispatcher is bound only when the producer has emitted the exact original
/// header's three checked text endpoints. Java null and Java throws remain
/// ordinary result values; an unexpected header is a native invariant failure.
pub type JavaThrowableVirtualTextDispatcher = fn(
    &dyn std::any::Any,
    JavaThrowableTextOperation,
) -> Result<Option<JavaExceptionText>, JavaException>;

#[derive(Clone)]
struct JavaExceptionOriginalSourceOwner {
    owner: std::sync::Arc<dyn std::any::Any + ::std::marker::Send + ::std::marker::Sync>,
    identity: usize,
    virtual_text: Option<JavaThrowableVirtualTextDispatcher>,
}

#[derive(Clone)]
struct JavaInvalidPathExceptionPayload {
    input: JavaExceptionText,
    reason: JavaExceptionText,
    index: i32,
}

#[derive(Clone)]
struct JavaTextParseExceptionPayload {
    error_offset: i32,
}

#[derive(Clone)]
pub struct JavaException {
    class_name: &'static str,
    binary_name: &'static str,
    message: Option<JavaExceptionText>,
    // Unset is Throwable's private self sentinel (initialization is open).
    // Set(None) is an explicitly initialized null cause. OnceLock also keeps
    // cause()'s borrowed header stable while every clone observes initCause.
    cause: std::sync::Arc<std::sync::OnceLock<Option<std::boxed::Box<JavaException>>>>,
    // This allocation is born once per Java Throwable. Clones retain both its
    // identity and mutable suppression state; it never retains its own owner.
    suppressed: std::sync::Arc<std::sync::Mutex<Vec<JavaException>>>,
    null_callback_receiver: bool,
    original_source_owner: Option<JavaExceptionOriginalSourceOwner>,
    invalid_path: Option<JavaInvalidPathExceptionPayload>,
    text_parse: Option<JavaTextParseExceptionPayload>,
    // Native IllegalCharsetNameException(String) retains its original input.
    // Outer None is missing constructor provenance. Some(None) is the valid
    // IllegalCharsetNameException(null) input, not a missing payload.
    illegal_charset_name: Option<Option<JavaExceptionText>>,
    // Both concrete coding exceptions store an int without validating it.
    // Their getMessage override formats it afresh; Throwable.detailMessage
    // itself remains null, as established by their no-argument superclass.
    coding_input_length: Option<i32>,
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
        self.reference_identity() == other.reference_identity()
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
        // Legal Java cause graphs can contain cycles. Never recurse into an
        // entire cause or SOURCE owner while formatting a native diagnostic.
        let cause = self.cause().map(|error|
            (error.reference_identity(), error.class_name(), error.get_message()));
        // Keep the lossless stored state available to diagnostics, together
        // with the existing Java text formatter's readable exception text.
        f.debug_struct("JavaException")
            .field("class_name", &self.class_name)
            .field("binary_name", &self.binary_name)
            .field("text", &format_args!("{}", self))
            .field("message", &self.message)
            .field("cause_initialized", &self.cause.get().is_some())
            .field("cause", &cause)
            .field("suppressed", &suppressed)
            .field("null_callback_receiver", &self.null_callback_receiver)
            .finish()
    }
}

impl JavaException {
    /// Identity of the retained original SOURCE allocation, or of this native
    /// Throwable when no SOURCE owner is attached. Text, metadata views and
    /// suppression mutations never change it; reading it invokes no operation.
    pub fn reference_identity(&self) -> *const () {
        self.original_source_owner.as_ref().map_or_else(
            || std::sync::Arc::as_ptr(&self.suppressed).cast(),
            |original| original.identity as *const (),
        )
    }

    /// Compiler-owned export of an authenticated final SOURCE header. The
    /// producer must prove current declaration, complete synchronized retained
    /// graph and emitted owning endpoint. Rust bounds alone grant no Java
    /// SOURCE permission. Never write this exported view into its owner's base.
    pub fn with_original_source_owner<T: std::any::Any + ::std::marker::Send + ::std::marker::Sync>(
        mut self,
        original: std::sync::Arc<T>,
    ) -> Self {
        let identity = std::sync::Arc::as_ptr(&original) as usize;
        if let Some(previous) = &self.original_source_owner {
            assert_eq!(previous.identity, identity, "compiler SOURCE Throwable original owner conflict");
            // Owner, erased header and any certified dispatcher are one cap.
            // Re-exporting the same allocation must not erase or reinterpret it.
            return self;
        }
        self.original_source_owner = Some(JavaExceptionOriginalSourceOwner {
            owner: std::sync::Arc::new(original),
            identity,
            virtual_text: None,
        });
        self
    }

    /// Compiler-owned export with an independently certified checked protocol.
    /// Registering the dispatcher invokes no source operation. The embedded
    /// native base remains uncapped, so this creates no owner-to-base backedge.
    pub fn with_original_source_owner_and_virtual_text<
        T: std::any::Any + ::std::marker::Send + ::std::marker::Sync,
    >(
        self,
        original: std::sync::Arc<T>,
        dispatcher: JavaThrowableVirtualTextDispatcher,
    ) -> Self {
        let mut exported = self.with_original_source_owner(original);
        let cap = exported
            .original_source_owner
            .as_mut()
            .expect("compiler original SOURCE owner export");
        // The first certified dispatcher remains attached to its exact header.
        // Function addresses are not Java provenance or stable identity proofs.
        if cap.virtual_text.is_none() {
            cap.virtual_text = Some(dispatcher);
        }
        exported
    }

    /// Exact positive original-header query. Absence grants no Java subtype
    /// nonmembership; checked recovery also needs its current target receipt.
    /// T is the complete stored header type, e.g. Arc<Mutex<SourcePayload>>.
    pub fn cloned_original_source_owner<T: Clone + std::any::Any>(&self) -> Option<T> {
        self.original_source_owner.as_ref()?.owner.as_ref().downcast_ref::<T>().cloned()
    }

    pub fn new(class_name: &'static str, message: impl Into<JavaExceptionText>) -> JavaException {
        JavaException::from_constructor(class_name, Some(message.into()), None)
    }

    /// Compatibility entry for existing native adapters: absent cause leaves
    /// initialization open; a present cause closes it. Constructor emission
    /// must select the explicit overload APIs to represent initialized null.
    pub fn from_constructor(
        class_name: &'static str,
        message: Option<JavaExceptionText>,
        cause: Option<JavaException>,
    ) -> JavaException {
        match cause {
            Some(cause) => Self::from_initialized_cause_constructor(class_name, message, Some(cause)),
            None => Self::from_open_cause_constructor(class_name, message),
        }
    }

    /// Throwable() and Throwable(String) leave initCause available once.
    pub fn from_open_cause_constructor(
        class_name: &'static str,
        message: Option<JavaExceptionText>,
    ) -> JavaException {
        JavaException {
            class_name,
            binary_name: java_exception_runtime_name(class_name),
            message,
            cause: std::sync::Arc::new(std::sync::OnceLock::new()),
            suppressed: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            null_callback_receiver: false,
            original_source_owner: None,
            invalid_path: None,
            text_parse: None,
            illegal_charset_name: None,
            coding_input_length: None,
        }
    }

    /// Throwable(String,Throwable) closes initialization even for null.
    pub fn from_initialized_cause_constructor(
        class_name: &'static str,
        message: Option<JavaExceptionText>,
        cause: Option<JavaException>,
    ) -> JavaException {
        let result = Self::from_open_cause_constructor(class_name, message);
        assert!(result.cause.set(cause.map(std::boxed::Box::new)).is_ok(),
            "new Java Throwable cause slot is empty");
        result
    }

    /// Exact native IllegalCharsetNameException(String): the same header is
    /// both detailMessage and charsetName for a nonnull input.
    pub fn from_illegal_charset_name(name: JavaExceptionText) -> JavaException {
        Self::from_nullable_illegal_charset_name(Some(name))
    }

    /// The original constructor applies String.valueOf(Object) only to its
    /// Throwable message, while retaining the nullable raw argument separately.
    /// Its no-cause overload leaves initCause open.
    pub fn from_nullable_illegal_charset_name(name: Option<JavaExceptionText>) -> JavaException {
        let message = name.clone().unwrap_or_else(|| java_exception_text_literal("null"));
        let mut error = Self::from_open_cause_constructor(
            "java.nio.charset.IllegalCharsetNameException", Some(message),
        );
        error.illegal_charset_name = Some(name);
        error
    }

    pub fn get_charset_name(&self) -> Option<JavaExceptionText> {
        self.illegal_charset_name.as_ref().expect(
            "unsupported native IllegalCharsetNameException.getCharsetName without constructor input",
        ).clone()
    }

    pub fn from_invalid_path(input: JavaExceptionText, reason: JavaExceptionText, index: i32) -> JavaException {
        if index < -1 {
            std::panic::panic_any(JavaException::from_constructor("IllegalArgumentException", None, None));
        }
        let mut message = JavaTextView::java_text_view(&reason).into_owned();
        if index >= 0 {
            message.push_text(&JavaUtf16::from_scalar(&format!(" at index {index}")));
        }
        message.push_text(&JavaUtf16::from_scalar(": "));
        message.push_text(&JavaTextView::java_text_view(&input));
        let mut error = JavaException::from_constructor(
            "InvalidPathException", Some(java_exception_text_from_utf16(message)), None,
        );
        error.invalid_path = Some(JavaInvalidPathExceptionPayload { input, reason, index });
        error
    }

    /// Native java.text.ParseException(String,int). Offsets may be negative;
    /// the Java constructor stores the supplied int without validation.
    pub fn from_text_parse_exception(message: Option<JavaExceptionText>, error_offset: i32) -> JavaException {
        let mut error = JavaException::from_constructor("java.text.ParseException", message, None);
        error.text_parse = Some(JavaTextParseExceptionPayload { error_offset });
        error
    }

    /// DateFormat.parse's original UTF16 message; no scalar/byte projection.
    pub fn from_text_parse_failure(input: &JavaUtf16, error_offset: i32) -> JavaException {
        let mut message = JavaUtf16::from_scalar("Unparseable date: \"");
        message.push_text(input);
        message.push_text(&JavaUtf16::from_scalar("\""));
        JavaException::from_text_parse_exception(Some(java_exception_text_from_utf16(message)), error_offset)
    }

    pub fn get_error_offset(&self) -> i32 {
        self.text_parse.as_ref().expect("unsupported java.text.ParseException.getErrorOffset without original native payload").error_offset
    }

    pub fn from_malformed_input(input_length: i32) -> JavaException {
        Self::from_coding_input_length("java.nio.charset.MalformedInputException", input_length)
    }

    pub fn from_unmappable_character(input_length: i32) -> JavaException {
        Self::from_coding_input_length("java.nio.charset.UnmappableCharacterException", input_length)
    }

    fn from_coding_input_length(class_name: &'static str, input_length: i32) -> JavaException {
        let mut error = Self::from_open_cause_constructor(class_name, None);
        error.coding_input_length = Some(input_length);
        error
    }

    pub fn get_input_length(&self) -> i32 {
        self.coding_input_length.expect("native coding exception getInputLength requires its original constructor payload")
    }

    pub fn from_invalid_path_units(input: Vec<u16>, reason: &str, index: i32) -> JavaException {
        JavaException::from_invalid_path(
            java_exception_text_from_utf16(JavaUtf16::from_units(input)),
            java_exception_text_from_utf16(JavaUtf16::from_scalar(reason)), index,
        )
    }

    pub fn get_input(&self) -> JavaExceptionText {
        self.invalid_path.as_ref().expect("unsupported InvalidPathException.getInput without original native payload").input.clone()
    }

    pub fn get_reason(&self) -> JavaExceptionText {
        self.invalid_path.as_ref().expect("unsupported InvalidPathException.getReason without original native payload").reason.clone()
    }

    pub fn get_index(&self) -> i32 {
        self.invalid_path.as_ref().expect("unsupported InvalidPathException.getIndex without original native payload").index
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

    /// Throwable(cause) evaluates virtual cause.toString exactly here. Merely
    /// exporting or transporting an original SOURCE owner performs no callback.
    /// A Java null result is a null detail message, not the four letters "null".
    pub fn from_cause_constructor_result(
        class_name: &'static str,
        cause: Option<JavaException>,
    ) -> Result<JavaException, JavaException> {
        let message = match cause.as_ref() {
            Some(cause) => cause.to_string_result()?,
            None => None,
        };
        Ok(JavaException::from_initialized_cause_constructor(
            class_name, message, cause,
        ))
    }

    pub fn from_cause_constructor(
        class_name: &'static str,
        cause: Option<JavaException>,
    ) -> JavaException {
        let message = cause.as_ref().map(JavaException::to_string);
        JavaException::from_initialized_cause_constructor(class_name, message, cause)
    }

    pub fn with_cause(
        class_name: &'static str,
        message: impl Into<JavaExceptionText>,
        cause: JavaException,
    ) -> JavaException {
        Self::from_initialized_cause_constructor(class_name, Some(message.into()), Some(cause))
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

    /// Query the compiler-emitted operation on a retained original header.
    /// No payload mutex/RefCell loan is acquired here. Generated endpoints must
    /// clone the exact owning header before invoking an owning source companion.
    fn original_source_virtual_text_result(
        &self,
        operation: JavaThrowableTextOperation,
    ) -> Option<Result<Option<JavaExceptionText>, JavaException>> {
        let original = self.original_source_owner.as_ref()?;
        let dispatcher = original.virtual_text.unwrap_or_else(|| {
            panic!(
                "native SOURCE Throwable invariant: retained original owner has no checked {:?} dispatcher",
                operation
            )
        });
        Some(dispatcher(original.owner.as_ref(), operation))
    }

    pub fn to_string_result(&self) -> Result<Option<JavaExceptionText>, JavaException> {
        match self.original_source_virtual_text_result(JavaThrowableTextOperation::ToString) {
            Some(result) => result,
            None => self.base_to_string_result().map(Some),
        }
    }

    pub fn get_localized_message_result(&self) -> Result<Option<JavaExceptionText>, JavaException> {
        match self
            .original_source_virtual_text_result(JavaThrowableTextOperation::GetLocalizedMessage)
        {
            Some(result) => result,
            None => self.base_get_localized_message_result(),
        }
    }

    pub fn get_message_result(&self) -> Result<Option<JavaExceptionText>, JavaException> {
        match self.original_source_virtual_text_result(JavaThrowableTextOperation::GetMessage) {
            Some(result) => result,
            None => Ok(self.get_message()),
        }
    }

    /// The nonvirtual Throwable.toString body still invokes virtual
    /// getLocalizedMessage on the most-derived original receiver. A source
    /// super call must export that owner before choosing this base operation.
    pub fn base_to_string_result(&self) -> Result<JavaExceptionText, JavaException> {
        Ok(java_exception_text_value(
            self.binary_name,
            self.get_localized_message_result()?,
        ))
    }

    /// The nonvirtual Throwable.getLocalizedMessage body invokes virtual
    /// getMessage; it bypasses only its own slot, not the nested Java call.
    pub fn base_get_localized_message_result(
        &self,
    ) -> Result<Option<JavaExceptionText>, JavaException> {
        self.get_message_result()
    }

    /// The native Throwable.getMessage body reads stored state without Java
    /// callbacks. It is also the endpoint for a matching native super call.
    pub fn base_get_message_result(&self) -> Result<Option<JavaExceptionText>, JavaException> {
        Ok(self.message.clone())
    }

    pub fn to_string(&self) -> JavaExceptionText {
        java_exception_text_value(self.binary_name, self.get_localized_message())
    }

    pub fn is_instance(&self, class_names: &[&str]) -> bool {
        class_names
            .iter()
            .any(|name| java_exception_is_subtype(self.binary_name, name))
    }

    pub fn cause_or_self_if_instance(self, class_names: &[&str]) -> JavaException {
        if let Some(cause) = self.cause().filter(|cause| cause.is_instance(class_names)) {
            cause.clone()
        } else {
            self
        }
    }

    pub fn get_message(&self) -> Option<JavaExceptionText> {
        if let Some(length) = self.coding_input_length {
            Some(java_exception_text_from_utf16(JavaUtf16::from_scalar(
                &format!("Input length = {length}"),
            )))
        } else {
            self.message.clone()
        }
    }

    pub fn get_localized_message(&self) -> Option<JavaExceptionText> {
        self.get_message()
    }

    pub fn cause(&self) -> Option<&JavaException> {
        self.cause.get().and_then(Option::as_deref)
    }

    pub fn get_cause(&self) -> Option<JavaException> {
        self.cause().cloned()
    }

    fn cause_already_initialized_error_result(
        &self,
        cause: Option<&JavaException>,
    ) -> Result<JavaException, JavaException> {
        // Objects.toString(nonnullCause, "a null") invokes its virtual text
        // once. A null result is rendered by concatenation as "null"; the
        // distinct "a null" text belongs only to a null cause reference.
        // No state or payload lock is held across this checked callback.
        let mut message = JavaUtf16::from_scalar("Can't overwrite cause with ");
        match cause {
            Some(cause) => match cause.to_string_result()? {
                Some(text) => message.push_text(&JavaTextView::java_text_view(&text)),
                None => message.push_text(&JavaUtf16::from_scalar("null")),
            },
            None => message.push_text(&JavaUtf16::from_scalar("a null")),
        }
        Ok(Self::from_initialized_cause_constructor("IllegalStateException",
            Some(java_exception_text_from_utf16(message)), Some(self.clone())))
    }

    /// Native Throwable.initCause. Successful initialization is shared by all
    /// aliases and returns this same owning Throwable view. The producer owns
    /// SOURCE export before invoking this method; an embedded base never gains
    /// a strong back-edge to its SOURCE owner.
    pub fn init_cause_result(&self, cause: Option<JavaException>) -> Result<JavaException, JavaException> {
        // JDK validation order: overwrite is diagnosed before self-causation.
        if self.cause.get().is_some() {
            return Err(self.cause_already_initialized_error_result(cause.as_ref())?);
        }
        if cause.as_ref().is_some_and(|cause|
            self == cause || std::sync::Arc::ptr_eq(&self.suppressed, &cause.suppressed))
        {
            return Err(Self::from_initialized_cause_constructor("IllegalArgumentException",
                Some("Self-causation not permitted".into()), Some(self.clone())));
        }
        // Set linearizes competing valid initializations. A failed self-cause
        // attempt can linearize at its initial open-state read, before a
        // concurrent successful set. No formatting callback runs in OnceLock.
        match self.cause.set(cause.map(std::boxed::Box::new)) {
            Ok(()) => Ok(self.clone()),
            Err(cause) => Err(self.cause_already_initialized_error_result(cause.as_deref())?),
        }
    }

    pub fn add_suppressed_result(&self, exception: JavaException) -> Result<(), JavaException> {
        // Self-suppression would also create an artificial strong self-cycle.
        // Validate it before acquiring the state lock or constructing an error.
        if self == &exception || std::sync::Arc::ptr_eq(&self.suppressed, &exception.suppressed) {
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
        // An actual Throwable proves this original runtime class is present.
        // Retain its pooled Class reference, including SOURCE binary identity;
        // the legacy name-only lookup does not establish a Class object birth.
        JavaClass::<()>::literal(self.binary_name)
    }
}

// java-class-initialization-exception-support-begin
impl JavaException {
    /// VM initialization diagnostics use the original Throwable metadata, not
    /// virtual SOURCE getMessage/toString calls. The cached diagnostic has no
    /// cause; the first thrown exception retains the original cause separately.
    pub fn class_initialization_diagnostic(&self, java_thread_name: &JavaExceptionText) -> Self {
        let mut text = JavaUtf16::from_scalar("Exception ");
        text.push_text(&JavaUtf16::from_scalar(self.binary_name));
        if let Some(message) = &self.message {
            text.push_text(&JavaUtf16::from_scalar(": "));
            text.push_text(&JavaTextView::java_text_view(message));
        }
        text.push_text(&JavaUtf16::from_scalar(" [in thread \""));
        text.push_text(&JavaTextView::java_text_view(java_thread_name));
        text.push_text(&JavaUtf16::from_scalar("\"]"));
        Self::from_constructor("java.lang.ExceptionInInitializerError",
            Some(java_exception_text_from_utf16(text)), None)
    }

    /// JLS first failure: Error identity is preserved; other Throwables are
    /// wrapped with a null detail message and the exact retained original cause.
    pub fn into_class_initialization_first_failure(self) -> Self {
        if self.is_instance(&["java.lang.Error"]) { self }
        else { Self::from_constructor("java.lang.ExceptionInInitializerError", None, Some(self)) }
    }

    /// Each later active use creates a fresh NCDFE, retaining the one cached
    /// diagnostic EIIE identity. Never rethrow the first initializing failure.
    pub fn failed_class_initialization(binary_name: &str, diagnostic: Self) -> Self {
        let mut text = JavaUtf16::from_scalar("Could not initialize class ");
        text.push_text(&JavaUtf16::from_scalar(binary_name));
        Self::from_constructor("java.lang.NoClassDefFoundError",
            Some(java_exception_text_from_utf16(text)), Some(diagnostic))
    }
}
// java-class-initialization-exception-support-end
