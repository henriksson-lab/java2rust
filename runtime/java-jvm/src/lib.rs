//! Opt-in, low-level JVM reference and instance-field mechanics.
//!
//! This crate grants no Java caller access or translator constructor authority.
//! Field metadata never caches object values. Final fields cannot be written
//! through this API; declaring JVM constructors must perform those stores.
//!
//! A JVM stays on its creator thread. References borrow it and may be used by
//! scoped workers: each native call acquires that thread's own JNI environment.
//! The borrow prevents destruction while a reference or worker still uses it.
//!
//! ```compile_fail
//! fn cannot_move_owner(vm: java2rust_jvm::Jvm) {
//!     std::thread::spawn(move || drop(vm));
//! }
//! ```
//!
//! ```compile_fail
//! fn cannot_outlive_owner() -> java2rust_jvm::JavaRef<'static> {
//!     let vm = java2rust_jvm::Jvm::start("", false).unwrap();
//!     vm.new_string(&[65]).unwrap()
//! }
//! ```

use std::{
    ffi::{CString, c_char, c_void},
    marker::PhantomData,
    ptr::{self, NonNull},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

type Raw = *mut c_void;
mod platform;
mod platform_ffi;
pub use platform::{BirthToken, Constructor, JavaArgument, JavaValue, Method, ValueKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostError {
    pub operation: &'static str,
    pub code: i32,
}

#[derive(Debug)]
pub enum Error<'vm> {
    Java(JavaRef<'vm>),
    Host(HostError),
}

impl std::fmt::Display for Error<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self, f)
    }
}
impl std::error::Error for Error<'_> {}
impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: native JVM status {}", self.operation, self.code)
    }
}
impl std::error::Error for HostError {}

pub type Result<'vm, T> = std::result::Result<T, Error<'vm>>;

/// One creation attempt per process. Drop/close runs on the creator thread.
/// It waits for owned thread-scope TLS cleanup, then Java non-daemon threads as
/// required by DestroyJavaVM.
pub struct Jvm {
    raw: Option<NonNull<ffi::Vm>>,
    _creator: PhantomData<Rc<()>>,
}

// SAFETY: shared methods do not mutate this Rust owner. The C bridge acquires
// a thread-local JNIEnv for every call and detaches only its own attachment.
// close needs &mut self and Drop cannot race outstanding shared borrows.
unsafe impl Sync for Jvm {}

impl Jvm {
    pub fn start(classpath: &str, check_jni: bool) -> std::result::Result<Self, HostError> {
        static ATTEMPTED: AtomicBool = AtomicBool::new(false);
        if ATTEMPTED
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(HostError {
                operation: "one JVM creation attempt per process",
                code: -100,
            });
        }
        let classpath = CString::new(classpath).map_err(|_| HostError {
            operation: "classpath contains NUL",
            code: -1,
        })?;
        let mut raw = ptr::null_mut();
        let status =
            unsafe { ffi::j2rjvm_create(classpath.as_ptr(), i32::from(check_jni), &mut raw) };
        if status != 0 {
            return Err(HostError {
                operation: "JNI_CreateJavaVM",
                code: status,
            });
        }
        let raw = NonNull::new(raw).ok_or(HostError {
            operation: "JNI_CreateJavaVM returned no owner",
            code: -3,
        })?;
        Ok(Self {
            raw: Some(raw),
            _creator: PhantomData,
        })
    }

    /// Live reference borrows prevent this mutable borrow. An explicit close
    /// reports native shutdown failure; Drop also performs best-effort cleanup.
    ///
    /// ```compile_fail
    /// fn cannot_close_with_live_reference(mut vm: java2rust_jvm::Jvm) {
    ///     let text = vm.new_string(&[65]).unwrap();
    ///     vm.close().unwrap();
    ///     drop(text);
    /// }
    /// ```
    pub fn close(&mut self) -> std::result::Result<(), HostError> {
        let Some(raw) = self.raw else {
            return Ok(());
        };
        let status = unsafe { ffi::j2rjvm_destroy(raw.as_ptr()) };
        if status != 0 {
            return Err(HostError {
                operation: "DestroyJavaVM",
                code: status,
            });
        }
        self.raw = None;
        Ok(())
    }

    /// Keep one Java thread identity across calls from the current Rust
    /// worker. Nested scopes may be dropped in any order. Calls made without
    /// a scope use a temporary attachment when the thread is detached.
    pub fn attach_thread(&self) -> Result<'_, ThreadScope<'_>> {
        let status = unsafe { ffi::j2rjvm_thread_scope_enter(self.handle()?) };
        self.completion("attach JVM thread scope", status, ptr::null_mut())?;
        Ok(ThreadScope {
            vm: self,
            _thread: PhantomData,
        })
    }

    /// Register the one exact static Bridge.invoke(int,Object,Object[]) native
    /// method for this mandatory outer control extent. The dedicated defined
    /// class must contain exactly that one native declaration. Each actual Class
    /// may be registered only once; later sessions need a fresh definition/loader.
    /// Its retired Class global is retained as immutable identity metadata until
    /// VM close, preventing old fetched entries from reaching a new context.
    /// This is runtime
    /// transport, not SOURCE constructor/access/dispatch authority.
    ///
    /// Forgetting the inner token cannot skip unregistration and callback drain.
    /// Handler panics are host failures and terminate the process at the JNI
    /// boundary; a panic in `run` is cleaned up and resumed on the Rust caller.
    ///
    /// ```compile_fail
    /// fn cannot_escape_session<'vm>(vm: &'vm java2rust_jvm::Jvm,
    ///     bridge: &java2rust_jvm::DefinedClass<'vm>) -> java2rust_jvm::CallbackSession<'vm> {
    ///     fn handler<'a>(_: java2rust_jvm::CallbackFrame<'a>)
    ///         -> java2rust_jvm::Result<'a, Option<java2rust_jvm::JavaRef<'a>>> { Ok(None) }
    ///     vm.with_callbacks(bridge, &handler, |session| session).unwrap()
    /// }
    /// ```
    pub fn with_callbacks<'vm, H, R>(
        &'vm self,
        bridge: &DefinedClass<'vm>,
        handler: &H,
        run: impl for<'session> FnOnce(CallbackSession<'session>) -> R,
    ) -> Result<'vm, R>
    where
        H: CallbackHandler,
    {
        // This attachment/controller is private: forgetting any token exposed
        // to run cannot bypass it. Native leases additionally cover OS TLS exit.
        let _attachment = self.attach_thread()?;
        let context = CallbackContext { vm: self, handler };
        self.action("register scoped callbacks", |vm, error| unsafe {
            ffi::j2rjvm_callbacks_begin(
                vm,
                bridge.class.0.raw(),
                callback_invoke::<H>,
                (&context as *const CallbackContext<'_, '_, H>)
                    .cast_mut()
                    .cast(),
                error,
            )
        })?;
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run(CallbackSession {
                _invariant: PhantomData,
                _thread: PhantomData,
            })
        }));
        // C closes admission before unregistering, drains every handler and
        // clears the borrowed pointer even if JNI unregistration itself fails.
        let cleanup = self.action(
            "unregister and drain scoped callbacks",
            |vm, error| unsafe { ffi::j2rjvm_callbacks_end(vm, error) },
        );
        match outcome {
            Ok(value) => {
                cleanup?;
                Ok(value)
            }
            Err(payload) => {
                drop(cleanup);
                std::panic::resume_unwind(payload)
            }
        }
    }

    /// Mechanical opt-in callsite authentication. Permits must come from the
    /// compiler's expected wrapper-bytecode census; this API does not establish
    /// SOURCE algorithm/caller authority by itself. Retains actual Class identity,
    /// exact method/descriptor/BCI, including multiple sites for one operation.
    /// Reflection/MethodHandle/direct bridge entry fails before handler dispatch.
    pub fn with_authenticated_callbacks<'vm, H, R>(
        &'vm self,
        bridge: &DefinedClass<'vm>,
        permits: &[CallbackPermit<'vm>],
        handler: &H,
        run: impl for<'session> FnOnce(CallbackSession<'session>) -> R,
    ) -> Result<'vm, R>
    where
        H: CallbackHandler,
    {
        if permits.is_empty()
            || permits.len() > i32::MAX as usize
            || !std::ptr::eq(bridge.class.0.owner.vm, self)
            || permits
                .iter()
                .any(|permit| !std::ptr::eq(permit.owner.class.0.owner.vm, self))
        {
            return Err(Error::Host(HostError {
                operation: "authenticated callback permits",
                code: -111,
            }));
        }
        // The caller cannot substitute an ambient Java tuple producer. Define
        // exactly the build-pinned runtime helper, then retain it in C until
        // the existing callback admission/handler lease has drained.
        let loader = self.new_definition_loader()?;
        let helper = self.define_class(
            &loader,
            include_bytes!(concat!(
                env!("OUT_DIR"),
                "/caller-helper/java2rust/jvm/runtime/CallerFrames.class"
            )),
        )?;
        let native_permits = permits
            .iter()
            .map(|permit| ffi::CallbackPermit {
                operation: permit.operation,
                owner: permit.owner.class.0.raw(),
                method: permit.method.as_ptr(),
                method_count: permit.method.len() as i32,
                descriptor: permit.descriptor.as_ptr(),
                descriptor_count: permit.descriptor.len() as i32,
                bci: permit.bci,
            })
            .collect::<Vec<_>>();
        // This attachment/controller is private: forgetting any token exposed
        // to run cannot bypass it. Native leases additionally cover OS TLS exit.
        let _attachment = self.attach_thread()?;
        let context = CallbackContext { vm: self, handler };
        self.action("register scoped callbacks", |vm, error| unsafe {
            ffi::j2rjvm_callbacks_begin_authenticated(
                vm,
                bridge.class.0.raw(),
                helper.class.0.raw(),
                native_permits.as_ptr(),
                native_permits.len() as i32,
                callback_invoke::<H>,
                (&context as *const CallbackContext<'_, '_, H>)
                    .cast_mut()
                    .cast(),
                error,
            )
        })?;
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run(CallbackSession {
                _invariant: PhantomData,
                _thread: PhantomData,
            })
        }));
        // C closes admission before unregistering, drains every handler and
        // clears the borrowed pointer even if JNI unregistration itself fails.
        let cleanup = self.action(
            "unregister and drain scoped callbacks",
            |vm, error| unsafe { ffi::j2rjvm_callbacks_end(vm, error) },
        );
        match outcome {
            Ok(value) => {
                cleanup?;
                Ok(value)
            }
            Err(payload) => {
                drop(cleanup);
                std::panic::resume_unwind(payload)
            }
        }
    }

    fn handle(&self) -> Result<'_, *mut ffi::Vm> {
        self.raw.map(NonNull::as_ptr).ok_or(Error::Host(HostError {
            operation: "JVM is closed",
            code: -101,
        }))
    }

    fn completion<'vm>(
        &'vm self,
        operation: &'static str,
        status: i32,
        error: Raw,
    ) -> Result<'vm, ()> {
        if status == 0 && error.is_null() {
            return Ok(());
        }
        if status == 1 && !error.is_null() {
            return Err(Error::Java(
                self.adopt(error).expect("nonnull owned Throwable"),
            ));
        }
        if !error.is_null() {
            // A malformed native completion never turns into successful Java.
            if let Some(raw) = self.raw {
                unsafe {
                    ffi::j2rjvm_global_delete(raw.as_ptr(), error);
                }
            }
        }
        Err(Error::Host(HostError {
            operation,
            code: status,
        }))
    }

    fn action<'vm>(
        &'vm self,
        operation: &'static str,
        call: impl FnOnce(*mut ffi::Vm, *mut Raw) -> i32,
    ) -> Result<'vm, ()> {
        let mut error = ptr::null_mut();
        let status = call(self.handle()?, &mut error);
        self.completion(operation, status, error)
    }

    fn object<'vm>(
        &'vm self,
        operation: &'static str,
        call: impl FnOnce(*mut ffi::Vm, *mut Raw, *mut Raw) -> i32,
    ) -> Result<'vm, Option<JavaRef<'vm>>> {
        let mut object = ptr::null_mut();
        let mut error = ptr::null_mut();
        let vm = self.handle()?;
        let status = call(vm, &mut object, &mut error);
        if let Err(error) = self.completion(operation, status, error) {
            if !object.is_null() {
                unsafe {
                    ffi::j2rjvm_global_delete(vm, object);
                }
            }
            return Err(error);
        }
        Ok(self.adopt(object))
    }

    fn required<'vm>(
        &'vm self,
        operation: &'static str,
        call: impl FnOnce(*mut ffi::Vm, *mut Raw, *mut Raw) -> i32,
    ) -> Result<'vm, JavaRef<'vm>> {
        self.object(operation, call)?.ok_or(Error::Host(HostError {
            operation,
            code: -3,
        }))
    }

    // Only successful native owned-global outputs enter here; no public raw
    // constructor exists. Sharing this owner copies a Java reference, not its
    // object or semantic payload, and does not allocate another VM reference.
    fn adopt(&self, raw: Raw) -> Option<JavaRef<'_>> {
        NonNull::new(raw).map(|raw| JavaRef {
            owner: Arc::new(Global { vm: self, raw }),
        })
    }

    pub fn new_string(&self, units: &[u16]) -> Result<'_, JavaRef<'_>> {
        let count = i32::try_from(units.len()).map_err(|_| {
            Error::Host(HostError {
                operation: "String length exceeds jsize",
                code: -1,
            })
        })?;
        self.required("NewString", |vm, out, error| unsafe {
            ffi::j2rjvm_string_new(vm, units.as_ptr(), count, out, error)
        })
    }

    pub fn string_units<'vm>(&'vm self, string: &JavaRef<'vm>) -> Result<'vm, Vec<u16>> {
        let mut count = 0;
        self.action("GetStringLength", |vm, error| unsafe {
            ffi::j2rjvm_string_length(vm, string.raw(), &mut count, error)
        })?;
        if count < 0 {
            return Err(Error::Host(HostError {
                operation: "negative String length",
                code: -1,
            }));
        }
        let mut units = vec![0; count as usize];
        self.action("GetStringRegion", |vm, error| unsafe {
            ffi::j2rjvm_string_copy(vm, string.raw(), units.as_mut_ptr(), count, error)
        })?;
        Ok(units)
    }

    /// Class.forName with an explicit system loader. This is not a model of
    /// caller-sensitive one-argument loading or arbitrary loader selection.
    pub fn load_class(&self, name: &[u16], initialize: bool) -> Result<'_, JavaClass<'_>> {
        let name = self.new_string(name)?;
        self.required("Class.forName system loader", |vm, out, error| unsafe {
            ffi::j2rjvm_load_class(vm, name.raw(), i32::from(initialize), out, error)
        })
        .map(JavaClass)
    }

    /// An empty child definition loader with the system loader as parent.
    /// It does not load SOURCE algorithms or discover classes by name.
    pub fn new_definition_loader(&self) -> Result<'_, DefinitionLoader<'_>> {
        self.required("new definition loader", |vm, out, error| unsafe {
            ffi::j2rjvm_new_definition_loader(vm, out, error)
        })
        .map(DefinitionLoader)
    }

    /// Submit exactly these bytes and retain the returned Class token. This
    /// receipt proves that definition event, not SOURCE/constructor authority.
    /// Retained bytes are the submitted input; JVM agents may transform them.
    /// Callers must additionally validate their compiler-owned expected bytes.
    pub fn define_class<'vm>(
        &'vm self,
        loader: &DefinitionLoader<'vm>,
        bytes: &[u8],
    ) -> Result<'vm, DefinedClass<'vm>> {
        let count = i32::try_from(bytes.len()).map_err(|_| {
            Error::Host(HostError {
                operation: "classfile length exceeds jsize",
                code: -1,
            })
        })?;
        let retained: Arc<[u8]> = bytes.into();
        let class = self.required("DefineClass exact bytes", |vm, out, error| unsafe {
            ffi::j2rjvm_define_class(vm, loader.0.raw(), bytes.as_ptr(), count, out, error)
        })?;
        Ok(DefinedClass {
            class: JavaClass(class),
            loader: loader.clone(),
            bytes: retained,
        })
    }

    pub fn class_of<'vm>(&'vm self, object: &JavaRef<'vm>) -> Result<'vm, JavaClass<'vm>> {
        self.required("GetObjectClass", |vm, out, error| unsafe {
            ffi::j2rjvm_class_of(vm, object.raw(), out, error)
        })
        .map(JavaClass)
    }

    pub fn class_name<'vm>(&'vm self, class: &JavaClass<'vm>) -> Result<'vm, Vec<u16>> {
        let name = self.required("Class.getName", |vm, out, error| unsafe {
            ffi::j2rjvm_class_name(vm, class.0.raw(), out, error)
        })?;
        self.string_units(&name)
    }

    pub fn throwable_message<'vm>(
        &'vm self,
        throwable: &JavaRef<'vm>,
    ) -> Result<'vm, Option<JavaRef<'vm>>> {
        self.object("Throwable.getMessage", |vm, out, error| unsafe {
            ffi::j2rjvm_throwable_message(vm, throwable.raw(), out, error)
        })
    }

    pub fn same<'vm>(
        &'vm self,
        left: Option<&JavaRef<'vm>>,
        right: Option<&JavaRef<'vm>>,
    ) -> Result<'vm, bool> {
        let mut same = 0;
        self.action("IsSameObject", |vm, error| unsafe {
            ffi::j2rjvm_same_object(vm, raw(left), raw(right), &mut same, error)
        })?;
        Ok(same != 0)
    }

    /// Mechanical receiver compatibility for an explicitly selected body.
    /// This supplies no SOURCE declaration or virtual-dispatch authority.
    pub fn check_receiver<'vm>(
        &'vm self,
        class: &JavaClass<'vm>,
        receiver: Option<&JavaRef<'vm>>,
    ) -> Result<'vm, ()> {
        self.action("checked receiver entry", |vm, error| unsafe {
            ffi::j2rjvm_check_receiver(vm, class.0.raw(), raw(receiver), error)
        })
    }

    /// Low-level fixture/runtime operation. Does not grant a translator SOURCE
    /// constructor capability, select a Rust body or bypass reflection access.
    pub fn new_public_zero<'vm>(&'vm self, class: &JavaClass<'vm>) -> Result<'vm, JavaRef<'vm>> {
        self.required("public zero-argument reflection", |vm, out, error| unsafe {
            ffi::j2rjvm_public_zero_constructor(vm, class.0.raw(), out, error)
        })
    }

    pub fn call_public_void_zero<'vm>(
        &'vm self,
        receiver: &JavaRef<'vm>,
        name: &[u16],
    ) -> Result<'vm, ()> {
        let name = self.new_string(name)?;
        self.action("public zero-argument void invocation", |vm, error| unsafe {
            ffi::j2rjvm_public_void_zero(vm, receiver.raw(), name.raw(), error)
        })
    }

    /// Metadata retains its VM borrow independently of the receiver and Class
    /// wrapper. It does not initialize the declaring class or acquire a JNI ID.
    ///
    /// ```compile_fail
    /// fn cannot_close_with_field(mut vm: java2rust_jvm::Jvm) {
    ///     let class = vm.load_class(&"C".encode_utf16().collect::<Vec<_>>(), false).unwrap();
    ///     let field = vm.declared_field(&class, &[120], &[73]).unwrap();
    ///     drop(class);
    ///     vm.close().unwrap();
    ///     drop(field);
    /// }
    /// ```
    pub fn declared_field<'vm>(
        &'vm self,
        class: &JavaClass<'vm>,
        name: &[u16],
        descriptor: &[u16],
    ) -> Result<'vm, Field<'vm>> {
        let name = self.new_string(name)?;
        let descriptor = self.new_string(descriptor)?;
        let mut info = ffi::FieldInfo::default();
        let completion = self.action("declared instance field metadata", |vm, error| unsafe {
            ffi::j2rjvm_declared_field(
                vm,
                class.0.raw(),
                name.raw(),
                descriptor.raw(),
                &mut info,
                error,
            )
        });
        if let Err(error) = completion {
            // A post-publication native cleanup failure can still leave owned
            // globals in the output structure. Discharge each exactly once.
            if let Some(vm) = self.raw {
                for reference in [info.declaring_class, info.field_type, info.reflected_field] {
                    if !reference.is_null() {
                        unsafe {
                            ffi::j2rjvm_global_delete(vm.as_ptr(), reference);
                        }
                    }
                }
            }
            return Err(error);
        }
        let declaring = self.adopt(info.declaring_class);
        let field_type = self.adopt(info.field_type);
        let reflected = self.adopt(info.reflected_field);
        match (declaring, field_type, reflected) {
            (Some(declaring), Some(field_type), Some(reflected)) => Ok(Field {
                vm: self,
                info,
                declaring: JavaClass(declaring),
                field_type: JavaClass(field_type),
                _reflected: reflected,
            }),
            _ => Err(Error::Host(HostError {
                operation: "incomplete declared field metadata",
                code: -3,
            })),
        }
    }
}

impl Drop for Jvm {
    fn drop(&mut self) {
        if let Some(raw) = self.raw.take() {
            unsafe {
                ffi::j2rjvm_destroy(raw.as_ptr());
            }
        }
    }
}

/// A current-thread attachment scope. Native TLS owns a separate lifetime
/// lease until detachment, so forgetting this guard cannot let JVM destruction
/// race thread-exit cleanup. Rust scope completion need not wait for OS TLS.
///
/// ```compile_fail
/// fn cannot_move_attachment(vm: &java2rust_jvm::Jvm) {
///     std::thread::scope(|scope| {
///         let attachment = vm.attach_thread().unwrap();
///         scope.spawn(move || drop(attachment));
///     });
/// }
/// ```
pub struct ThreadScope<'vm> {
    vm: &'vm Jvm,
    _thread: PhantomData<Rc<()>>,
}
impl Drop for ThreadScope<'_> {
    fn drop(&mut self) {
        if let Some(vm) = self.vm.raw {
            unsafe {
                ffi::j2rjvm_thread_scope_exit(vm.as_ptr());
            }
        }
    }
}

/// Per-call actual JVM globals. Null array and null elements remain distinct.
/// These references cannot outlive the admitted callback frame; copy reference
/// identity with Clone, never copy/mirror Java payload state.
/// One exact wrapper callsite, not a SOURCE execution or access receipt.
/// Class identity is obtainable here only from an actual submitted definition.
#[derive(Debug, Clone)]
pub struct CallbackPermit<'vm> {
    operation: i32,
    owner: DefinedClass<'vm>,
    method: Vec<u16>,
    descriptor: Vec<u16>,
    bci: i32,
}
impl<'vm> CallbackPermit<'vm> {
    pub fn new(
        operation: i32,
        owner: &DefinedClass<'vm>,
        method: &[u16],
        descriptor: &[u16],
        bci: i32,
    ) -> Result<'vm, Self> {
        if operation < 0
            || bci < 0
            || method.is_empty()
            || method.len() > i32::MAX as usize
            || descriptor.len() > i32::MAX as usize
            || descriptor.first() != Some(&40)
            || !descriptor.contains(&41)
            || descriptor.last() == Some(&41)
        {
            return Err(Error::Host(HostError {
                operation: "callback callsite permit",
                code: -111,
            }));
        }
        Ok(Self {
            operation,
            owner: owner.clone(),
            method: method.into(),
            descriptor: descriptor.into(),
            bci,
        })
    }
}

pub struct CallbackFrame<'call> {
    pub vm: &'call Jvm,
    pub operation: i32,
    pub receiver: Option<JavaRef<'call>>,
    pub slots: Option<Vec<Option<JavaRef<'call>>>>,
}

/// A handler may borrow ordinary Rust state from the mandatory outer session.
/// The generic method prevents callback-frame references escaping their call.
pub trait CallbackHandler: Sync {
    fn invoke<'call>(
        &'call self,
        frame: CallbackFrame<'call>,
    ) -> Result<'call, Option<JavaRef<'call>>>;
}
impl<F> CallbackHandler for F
where
    F: for<'call> Fn(CallbackFrame<'call>) -> Result<'call, Option<JavaRef<'call>>> + Sync,
{
    fn invoke<'call>(
        &'call self,
        frame: CallbackFrame<'call>,
    ) -> Result<'call, Option<JavaRef<'call>>> {
        self(frame)
    }
}

/// Marks the mandatory callback control extent. This token owns no cleanup;
/// the enclosing with_callbacks always unregisters/drains, even if forgotten.
pub struct CallbackSession<'session> {
    _invariant: PhantomData<&'session mut &'session ()>,
    _thread: PhantomData<Rc<()>>,
}
struct CallbackContext<'vm, 'handler, H> {
    vm: &'vm Jvm,
    handler: &'handler H,
}

unsafe extern "C" fn callback_release(context: Raw) {
    // C invokes this exactly once while the native-entry/context lease is held,
    // after installing a JNI local result or the pending original Throwable.
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        drop(Box::from_raw(context.cast::<JavaRef<'_>>()));
    }));
    if outcome.is_err() {
        std::process::abort();
    }
}
fn callback_reference(status: i32, reference: JavaRef<'_>) -> ffi::CallbackOutput {
    let object = reference.raw();
    ffi::CallbackOutput {
        status,
        object,
        release_context: Box::into_raw(Box::new(reference)).cast(),
        release: Some(callback_release),
    }
}
unsafe extern "C" fn callback_invoke<H>(
    context: Raw,
    operation: i32,
    receiver: Raw,
    slots: *mut Raw,
    count: i32,
    null_slots: i32,
) -> ffi::CallbackOutput
where
    H: CallbackHandler,
{
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // SAFETY: admission increments the permanent C active-handler lease
        // before reading this pointer. The private outer controller keeps this
        // stack context and all handler borrows live until that lease drains.
        let context = unsafe { &*context.cast::<CallbackContext<'_, '_, H>>() };
        let vm = context.vm;
        let receiver = vm.adopt(receiver);
        let arguments = if null_slots != 0 {
            None
        } else {
            // All input globals transfer from C. Adopt every element before
            // user code; C frees only its temporary pointer array afterward.
            let raw_slots = if count == 0 {
                &[][..]
            } else {
                unsafe { std::slice::from_raw_parts(slots, count as usize) }
            };
            Some(raw_slots.iter().map(|raw| vm.adopt(*raw)).collect())
        };
        match context.handler.invoke(CallbackFrame {
            vm,
            operation,
            receiver,
            slots: arguments,
        }) {
            Ok(Some(value)) => callback_reference(0, value),
            Ok(None) => ffi::CallbackOutput::empty(0),
            Err(Error::Java(throwable)) => callback_reference(1, throwable),
            Err(Error::Host(error)) => {
                eprintln!("java2rust-jvm host callback refusal: {error}");
                ffi::CallbackOutput::empty(-104)
            }
        }
    }));
    match outcome {
        Ok(output) => output,
        Err(_) => {
            eprintln!("java2rust-jvm caught Rust panic at JNI callback boundary");
            ffi::CallbackOutput::empty(-105)
        }
    }
}

struct Global<'vm> {
    vm: &'vm Jvm,
    raw: NonNull<c_void>,
}
// SAFETY: these are owned JNI GLOBAL references, not local references/JNIEnv.
// Every operation (including deletion) obtains the current thread's environment;
// the borrow keeps the VM alive through the last Arc owner and scoped worker.
unsafe impl Send for Global<'_> {}
unsafe impl Sync for Global<'_> {}
impl Drop for Global<'_> {
    fn drop(&mut self) {
        if let Some(vm) = self.vm.raw {
            unsafe {
                ffi::j2rjvm_global_delete(vm.as_ptr(), self.raw.as_ptr());
            }
        }
    }
}

#[derive(Clone)]
pub struct JavaRef<'vm> {
    owner: Arc<Global<'vm>>,
}
impl std::fmt::Debug for JavaRef<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("JavaRef(actual JNI global)")
    }
}
impl<'vm> JavaRef<'vm> {
    fn raw(&self) -> Raw {
        self.owner.raw.as_ptr()
    }
    pub fn try_duplicate_global(&self) -> Result<'vm, Self> {
        self.owner
            .vm
            .required("NewGlobalRef", |vm, out, error| unsafe {
                ffi::j2rjvm_global_clone(vm, self.raw(), out, error)
            })
    }
}
fn raw(value: Option<&JavaRef<'_>>) -> Raw {
    value.map_or(ptr::null_mut(), JavaRef::raw)
}

#[derive(Debug, Clone)]
pub struct JavaClass<'vm>(JavaRef<'vm>);
impl<'vm> JavaClass<'vm> {
    pub fn as_reference(&self) -> &JavaRef<'vm> {
        &self.0
    }
}

#[derive(Debug, Clone)]
pub struct DefinitionLoader<'vm>(JavaRef<'vm>);
impl<'vm> DefinitionLoader<'vm> {
    pub fn as_reference(&self) -> &JavaRef<'vm> {
        &self.0
    }
}

/// A successful explicit definition, anchored to actual bytes, loader and Class.
/// No public constructor can turn an arbitrary loaded class into this receipt.
#[derive(Debug, Clone)]
pub struct DefinedClass<'vm> {
    class: JavaClass<'vm>,
    loader: DefinitionLoader<'vm>,
    bytes: Arc<[u8]>,
}
impl<'vm> DefinedClass<'vm> {
    pub fn class(&self) -> &JavaClass<'vm> {
        &self.class
    }
    pub fn loader(&self) -> &DefinitionLoader<'vm> {
        &self.loader
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Int,
    Boolean,
    Char,
    Reference,
}

pub struct Field<'vm> {
    vm: &'vm Jvm,
    info: ffi::FieldInfo,
    declaring: JavaClass<'vm>,
    field_type: JavaClass<'vm>,
    _reflected: JavaRef<'vm>,
}
impl std::fmt::Debug for Field<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Field")
            .field("kind", &self.kind())
            .field("static", &self.is_static())
            .field("final", &self.is_final())
            .finish()
    }
}
// SAFETY: reflected fields and flags are immutable. Retained declaring/type
// globals keep definitions alive; per-thread JNI operations check receivers.
unsafe impl Send for Field<'_> {}
unsafe impl Sync for Field<'_> {}

macro_rules! primitive_field {
    ($visibility:vis $get:ident, $set:ident, $ty:ty, $native_get:ident, $native_set:ident) => {
        $visibility fn $get(&self, receiver: Option<&JavaRef<'_>>) -> Result<'vm, $ty> {
            let mut value: $ty = Default::default();
            self.vm.action(stringify!($native_get), |vm, error| unsafe {
                ffi::$native_get(vm, &self.info, raw(receiver), &mut value, error)
            })?;
            Ok(value)
        }
        $visibility fn $set(&self, receiver: Option<&JavaRef<'_>>, value: $ty) -> Result<'vm, ()> {
            self.vm.action(stringify!($native_set), |vm, error| unsafe {
                ffi::$native_set(vm, &self.info, raw(receiver), value, error)
            })
        }
    };
}

impl<'vm> Field<'vm> {
    pub fn kind(&self) -> FieldKind {
        match self.info.kind {
            1 => FieldKind::Int,
            2 => FieldKind::Boolean,
            3 => FieldKind::Char,
            4 => FieldKind::Reference,
            _ => unreachable!("native metadata must supply a supported field kind"),
        }
    }
    pub fn is_static(&self) -> bool {
        self.info.is_static != 0
    }
    pub fn is_final(&self) -> bool {
        self.info.is_final != 0
    }
    pub fn declaring_class(&self) -> &JavaClass<'vm> {
        &self.declaring
    }
    pub fn field_type(&self) -> &JavaClass<'vm> {
        &self.field_type
    }
    primitive_field!(pub get_int, set_int, i32, j2rjvm_field_get_int, j2rjvm_field_set_int);
    primitive_field!(
        get_boolean_raw,
        set_boolean_raw,
        u8,
        j2rjvm_field_get_boolean,
        j2rjvm_field_set_boolean
    );
    primitive_field!(pub get_char, set_char, u16, j2rjvm_field_get_char, j2rjvm_field_set_char);
    pub fn get_boolean(&self, receiver: Option<&JavaRef<'_>>) -> Result<'vm, bool> {
        self.get_boolean_raw(receiver).map(|value| value != 0)
    }
    pub fn set_boolean(&self, receiver: Option<&JavaRef<'_>>, value: bool) -> Result<'vm, ()> {
        self.set_boolean_raw(receiver, u8::from(value))
    }
    pub fn get_reference(
        &self,
        receiver: Option<&JavaRef<'_>>,
    ) -> Result<'vm, Option<JavaRef<'vm>>> {
        self.vm.object("GetObjectField", |vm, out, error| unsafe {
            ffi::j2rjvm_field_get_reference(vm, &self.info, raw(receiver), out, error)
        })
    }
    pub fn set_reference(
        &self,
        receiver: Option<&JavaRef<'_>>,
        value: Option<&JavaRef<'_>>,
    ) -> Result<'vm, ()> {
        self.vm.action("SetObjectField", |vm, error| unsafe {
            ffi::j2rjvm_field_set_reference(vm, &self.info, raw(receiver), raw(value), error)
        })
    }
}

mod ffi {
    use super::{Raw, c_char};
    #[repr(C)]
    pub struct Vm {
        _private: [u8; 0],
    }
    #[repr(C)]
    #[derive(Default)]
    pub struct FieldInfo {
        pub declaring_class: Raw,
        pub field_type: Raw,
        pub reflected_field: Raw,
        pub kind: i32,
        pub is_static: i32,
        pub is_final: i32,
    }
    #[repr(C)]
    pub struct CallbackOutput {
        pub status: i32,
        pub object: Raw,
        pub release_context: Raw,
        pub release: Option<unsafe extern "C" fn(Raw)>,
    }
    impl CallbackOutput {
        pub fn empty(status: i32) -> Self {
            Self {
                status,
                object: std::ptr::null_mut(),
                release_context: std::ptr::null_mut(),
                release: None,
            }
        }
    }
    #[repr(C)]
    pub struct CallbackPermit {
        pub operation: i32,
        pub owner: Raw,
        pub method: *const u16,
        pub method_count: i32,
        pub descriptor: *const u16,
        pub descriptor_count: i32,
        pub bci: i32,
    }
    pub type CallbackFn = unsafe extern "C" fn(Raw, i32, Raw, *mut Raw, i32, i32) -> CallbackOutput;
    unsafe extern "C" {
        pub fn j2rjvm_callbacks_begin(
            vm: *mut Vm,
            bridge: Raw,
            invoke: CallbackFn,
            context: Raw,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_callbacks_begin_authenticated(
            vm: *mut Vm,
            bridge: Raw,
            helper: Raw,
            permits: *const CallbackPermit,
            count: i32,
            invoke: CallbackFn,
            context: Raw,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_callbacks_end(vm: *mut Vm, error: *mut Raw) -> i32;
        pub fn j2rjvm_create(classpath: *const c_char, check_jni: i32, result: *mut *mut Vm)
        -> i32;
        pub fn j2rjvm_destroy(vm: *mut Vm) -> i32;
        pub fn j2rjvm_thread_scope_enter(vm: *mut Vm) -> i32;
        pub fn j2rjvm_thread_scope_exit(vm: *mut Vm) -> i32;
        pub fn j2rjvm_global_clone(
            vm: *mut Vm,
            object: Raw,
            result: *mut Raw,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_global_delete(vm: *mut Vm, object: Raw) -> i32;
        pub fn j2rjvm_same_object(
            vm: *mut Vm,
            left: Raw,
            right: Raw,
            same: *mut i32,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_string_new(
            vm: *mut Vm,
            units: *const u16,
            count: i32,
            result: *mut Raw,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_string_length(
            vm: *mut Vm,
            string: Raw,
            length: *mut i32,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_string_copy(
            vm: *mut Vm,
            string: Raw,
            units: *mut u16,
            count: i32,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_load_class(
            vm: *mut Vm,
            name: Raw,
            initialize: i32,
            result: *mut Raw,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_new_definition_loader(vm: *mut Vm, result: *mut Raw, error: *mut Raw) -> i32;
        pub fn j2rjvm_define_class(
            vm: *mut Vm,
            loader: Raw,
            bytes: *const u8,
            count: i32,
            result: *mut Raw,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_check_receiver(
            vm: *mut Vm,
            class: Raw,
            receiver: Raw,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_class_of(vm: *mut Vm, object: Raw, result: *mut Raw, error: *mut Raw) -> i32;
        pub fn j2rjvm_class_name(vm: *mut Vm, class: Raw, result: *mut Raw, error: *mut Raw)
        -> i32;
        pub fn j2rjvm_throwable_message(
            vm: *mut Vm,
            throwable: Raw,
            result: *mut Raw,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_public_zero_constructor(
            vm: *mut Vm,
            class: Raw,
            result: *mut Raw,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_public_void_zero(
            vm: *mut Vm,
            receiver: Raw,
            name: Raw,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_declared_field(
            vm: *mut Vm,
            class: Raw,
            name: Raw,
            descriptor: Raw,
            result: *mut FieldInfo,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_field_get_int(
            vm: *mut Vm,
            field: *const FieldInfo,
            receiver: Raw,
            value: *mut i32,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_field_set_int(
            vm: *mut Vm,
            field: *const FieldInfo,
            receiver: Raw,
            value: i32,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_field_get_boolean(
            vm: *mut Vm,
            field: *const FieldInfo,
            receiver: Raw,
            value: *mut u8,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_field_set_boolean(
            vm: *mut Vm,
            field: *const FieldInfo,
            receiver: Raw,
            value: u8,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_field_get_char(
            vm: *mut Vm,
            field: *const FieldInfo,
            receiver: Raw,
            value: *mut u16,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_field_set_char(
            vm: *mut Vm,
            field: *const FieldInfo,
            receiver: Raw,
            value: u16,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_field_get_reference(
            vm: *mut Vm,
            field: *const FieldInfo,
            receiver: Raw,
            result: *mut Raw,
            error: *mut Raw,
        ) -> i32;
        pub fn j2rjvm_field_set_reference(
            vm: *mut Vm,
            field: *const FieldInfo,
            receiver: Raw,
            value: Raw,
            error: *mut Raw,
        ) -> i32;
    }
}
