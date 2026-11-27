//! Checked direct JNI mechanics. These handles grant no Java caller access,
//! selected SOURCE body/constructor authority or virtual interface capability.
use super::platform_ffi as ffi;
use super::{Error, Field, HostError, JavaClass, JavaRef, Jvm, Raw, Result, ThreadScope, raw};
use std::{
    ptr::{self, NonNull},
    sync::Arc,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    Void,
    Int,
    Boolean,
    Char,
    Reference,
    Double,
}
#[derive(Debug, Clone, Copy)]
pub enum JavaArgument<'a> {
    Int(i32),
    Boolean(bool),
    Char(u16),
    Double(f64),
    Reference(Option<&'a JavaRef<'a>>),
}
impl JavaArgument<'_> {
    fn native(self) -> ffi::Value {
        match self {
            Self::Int(value) => ffi::Value {
                kind: 1,
                payload: ffi::Payload { i: value },
            },
            Self::Boolean(value) => ffi::Value {
                kind: 2,
                payload: ffi::Payload { z: u8::from(value) },
            },
            Self::Char(value) => ffi::Value {
                kind: 3,
                payload: ffi::Payload { c: value },
            },
            Self::Double(value) => ffi::Value {
                kind: 5,
                payload: ffi::Payload { d: value },
            },
            Self::Reference(value) => ffi::Value {
                kind: 4,
                payload: ffi::Payload {
                    reference: raw(value),
                },
            },
        }
    }
}
#[derive(Debug)]
pub enum JavaValue<'vm> {
    Void,
    Int(i32),
    Boolean(bool),
    Char(u16),
    Double(f64),
    Reference(Option<JavaRef<'vm>>),
}
fn mismatch<'vm, T>() -> Result<'vm, T> {
    Err(Error::Host(HostError {
        operation: "JNI value kind mismatch",
        code: -112,
    }))
}
impl<'vm> JavaValue<'vm> {
    pub fn into_int(self) -> Result<'vm, i32> {
        if let Self::Int(value) = self {
            Ok(value)
        } else {
            mismatch()
        }
    }
    pub fn into_boolean(self) -> Result<'vm, bool> {
        if let Self::Boolean(value) = self {
            Ok(value)
        } else {
            mismatch()
        }
    }
    pub fn into_char(self) -> Result<'vm, u16> {
        if let Self::Char(value) = self {
            Ok(value)
        } else {
            mismatch()
        }
    }
    pub fn into_double(self) -> Result<'vm, f64> {
        if let Self::Double(value) = self {
            Ok(value)
        } else {
            mismatch()
        }
    }
    pub fn into_reference(self) -> Result<'vm, Option<JavaRef<'vm>>> {
        if let Self::Reference(value) = self {
            Ok(value)
        } else {
            mismatch()
        }
    }
    pub fn into_void(self) -> Result<'vm, ()> {
        if let Self::Void = self {
            Ok(())
        } else {
            mismatch()
        }
    }
}
fn arguments(values: &[JavaArgument<'_>]) -> std::result::Result<Vec<ffi::Value>, HostError> {
    if values.len() > i32::MAX as usize {
        return Err(HostError {
            operation: "JNI argument count",
            code: -1,
        });
    }
    Ok(values.iter().copied().map(JavaArgument::native).collect())
}
fn kind(kind: i32) -> ValueKind {
    match kind {
        0 => ValueKind::Void,
        1 => ValueKind::Int,
        2 => ValueKind::Boolean,
        3 => ValueKind::Char,
        4 => ValueKind::Reference,
        5 => ValueKind::Double,
        _ => unreachable!("checked native metadata"),
    }
}
fn completion<'vm>(
    vm: &'vm Jvm,
    operation: &'static str,
    status: i32,
    value: ffi::Value,
    error: Raw,
) -> Result<'vm, JavaValue<'vm>> {
    if let Err(error) = vm.completion(operation, status, error) {
        if value.kind == 4 {
            let reference = unsafe { value.payload.reference };
            if !reference.is_null() {
                if let Some(raw) = vm.raw {
                    unsafe {
                        super::ffi::j2rjvm_global_delete(raw.as_ptr(), reference);
                    }
                }
            }
        }
        return Err(error);
    }
    // Each active union lane is selected by checked native metadata.
    Ok(unsafe {
        match value.kind {
            0 => JavaValue::Void,
            1 => JavaValue::Int(value.payload.i),
            2 => JavaValue::Boolean(value.payload.z != 0),
            3 => JavaValue::Char(value.payload.c),
            4 => JavaValue::Reference(vm.adopt(value.payload.reference)),
            5 => JavaValue::Double(value.payload.d),
            _ => return mismatch(),
        }
    })
}
struct Member<'vm> {
    vm: &'vm Jvm,
    raw: NonNull<ffi::Member>,
    shape: ffi::Shape,
    owner: JavaClass<'vm>,
}
// SAFETY: immutable metadata owns actual global Class/reflection references;
// every operation/drop acquires the current thread's JNI environment.
unsafe impl Send for Member<'_> {}
unsafe impl Sync for Member<'_> {}
impl Drop for Member<'_> {
    fn drop(&mut self) {
        if let Some(vm) = self.vm.raw {
            unsafe {
                ffi::j2rjvm_member_drop(vm.as_ptr(), self.raw.as_ptr());
            }
        }
    }
}
#[derive(Clone)]
pub struct Method<'vm> {
    member: Arc<Member<'vm>>,
    interface: Option<Arc<InterfaceCallsite<'vm>>>,
}
struct InterfaceCallsite<'vm> {
    member: Arc<Member<'vm>>,
    raw: NonNull<ffi::InterfaceCallsite>,
}
// SAFETY: immutable global-reference metadata, with per-thread JNI acquisition
// for invocation and drop. The retained member keeps its borrowed C pointer live.
unsafe impl Send for InterfaceCallsite<'_> {}
unsafe impl Sync for InterfaceCallsite<'_> {}
impl Drop for InterfaceCallsite<'_> {
    fn drop(&mut self) {
        if let Some(vm) = self.member.vm.raw {
            unsafe {
                ffi::j2rjvm_interface_drop(vm.as_ptr(), self.raw.as_ptr());
            }
        }
    }
}
#[derive(Clone)]
pub struct Constructor<'vm> {
    member: Arc<Member<'vm>>,
}
impl std::fmt::Debug for Method<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Method")
            .field("result", &self.return_kind())
            .field("parameters", &self.parameter_count())
            .finish()
    }
}
impl std::fmt::Debug for Constructor<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Constructor")
            .field("parameters", &self.member.shape.arity)
            .finish()
    }
}
impl Jvm {
    /// Test a retained, actual Throwable against any actual Class without
    /// initializing the selector. This is a type predicate, not Java catch or
    /// caller authority. A non-Throwable input is a host contract error.
    pub fn throwable_is_instance<'vm>(
        &'vm self,
        class: &JavaClass<'vm>,
        throwable: &JavaRef<'vm>,
    ) -> Result<'vm, bool> {
        let mut matches = 0;
        let mut error = ptr::null_mut();
        let status = unsafe {
            ffi::j2rjvm_throwable_is_instance(
                self.handle()?,
                raw(Some(class.as_reference())),
                raw(Some(throwable)),
                &mut matches,
                &mut error,
            )
        };
        self.completion("Throwable instance predicate", status, error)?;
        Ok(matches != 0)
    }
    fn declared_member<'vm>(
        &'vm self,
        owner: &JavaClass<'vm>,
        name: &[u16],
        descriptor: &[u16],
        ctor: bool,
    ) -> Result<'vm, Arc<Member<'vm>>> {
        let name = self.new_string(name)?;
        let descriptor = self.new_string(descriptor)?;
        let mut member = ptr::null_mut();
        let mut shape = ffi::Shape::default();
        let result = self.action("declared JNI member metadata", |vm, error| unsafe {
            ffi::j2rjvm_member_lookup(
                vm,
                owner.0.raw(),
                name.raw(),
                descriptor.raw(),
                i32::from(ctor),
                &mut member,
                &mut shape,
                error,
            )
        });
        if let Err(error) = result {
            if !member.is_null() {
                if let Some(vm) = self.raw {
                    unsafe {
                        ffi::j2rjvm_member_drop(vm.as_ptr(), member);
                    }
                }
            }
            return Err(error);
        }
        let raw = NonNull::new(member).ok_or(Error::Host(HostError {
            operation: "missing declared member",
            code: -3,
        }))?;
        Ok(Arc::new(Member {
            vm: self,
            raw,
            shape,
            owner: owner.clone(),
        }))
    }
    /// Exact DECLARED full descriptor, including return type. Metadata lookup
    /// does not initialize its owner; active invocation acquires a checked ID.
    pub fn declared_method<'vm>(
        &'vm self,
        owner: &JavaClass<'vm>,
        name: &[u16],
        descriptor: &[u16],
    ) -> Result<'vm, Method<'vm>> {
        Ok(Method {
            member: self.declared_member(owner, name, descriptor, false)?,
            interface: None,
        })
    }
    pub fn declared_constructor<'vm>(
        &'vm self,
        owner: &JavaClass<'vm>,
        descriptor: &[u16],
    ) -> Result<'vm, Constructor<'vm>> {
        Ok(Constructor {
            member: self.declared_member(
                owner,
                &"<init>".encode_utf16().collect::<Vec<_>>(),
                descriptor,
                true,
            )?,
        })
    }
    pub fn array_length(&self, array: Option<&JavaRef<'_>>) -> Result<'_, i32> {
        let mut value = 0;
        self.action("array length", |vm, error| unsafe {
            ffi::j2rjvm_array_length(vm, raw(array), &mut value, error)
        })?;
        Ok(value)
    }
    pub fn new_char_array(&self, length: i32) -> Result<'_, JavaRef<'_>> {
        self.required("new char array", |vm, out, error| unsafe {
            ffi::j2rjvm_char_array_new(vm, length, out, error)
        })
    }
    pub fn char_array_get(&self, array: Option<&JavaRef<'_>>, index: i32) -> Result<'_, u16> {
        let mut value = 0;
        self.action("char array read", |vm, error| unsafe {
            ffi::j2rjvm_char_array_get(vm, raw(array), index, &mut value, error)
        })?;
        Ok(value)
    }
    pub fn char_array_set(
        &self,
        array: Option<&JavaRef<'_>>,
        index: i32,
        value: u16,
    ) -> Result<'_, ()> {
        self.action("char array write", |vm, error| unsafe {
            ffi::j2rjvm_char_array_set(vm, raw(array), index, value, error)
        })
    }
    pub fn new_object_array<'vm>(
        &'vm self,
        component: &JavaClass<'vm>,
        length: i32,
        initial: Option<&JavaRef<'_>>,
    ) -> Result<'vm, JavaRef<'vm>> {
        self.required("new object array", |vm, out, error| unsafe {
            ffi::j2rjvm_object_array_new(vm, component.0.raw(), length, raw(initial), out, error)
        })
    }
    pub fn object_array_get(
        &self,
        array: Option<&JavaRef<'_>>,
        index: i32,
    ) -> Result<'_, Option<JavaRef<'_>>> {
        self.object("object array read", |vm, out, error| unsafe {
            ffi::j2rjvm_object_array_get(vm, raw(array), index, out, error)
        })
    }
    pub fn object_array_set(
        &self,
        array: Option<&JavaRef<'_>>,
        index: i32,
        value: Option<&JavaRef<'_>>,
    ) -> Result<'_, ()> {
        self.action("object array write", |vm, error| unsafe {
            ffi::j2rjvm_object_array_set(vm, raw(array), index, raw(value), error)
        })
    }
}
impl<'vm> Method<'vm> {
    /// Prepare the exact public nonstatic interface Method using publicLookup.
    /// This is JVM transport, not Java source caller or execution authority.
    /// Public lookup additionally enforces actual module accessibility.
    /// The original metadata handle is unchanged, and legacy virtual/nonvirtual
    /// calls continue to refuse interfaces, including on this returned handle.
    pub fn prepare_public_interface(&self) -> Result<'vm, Method<'vm>> {
        if self.interface.is_some() {
            return Ok(self.clone());
        }
        let vm = self.member.vm;
        let mut callsite = ptr::null_mut();
        let result = vm.action(
            "prepare public interface callsite",
            |raw_vm, error| unsafe {
                ffi::j2rjvm_interface_prepare(
                    raw_vm,
                    self.member.raw.as_ptr(),
                    &mut callsite,
                    error,
                )
            },
        );
        if let Err(error) = result {
            if !callsite.is_null() {
                if let Some(raw_vm) = vm.raw {
                    unsafe {
                        ffi::j2rjvm_interface_drop(raw_vm.as_ptr(), callsite);
                    }
                }
            }
            return Err(error);
        }
        let raw = NonNull::new(callsite).ok_or(Error::Host(HostError {
            operation: "missing public interface callsite",
            code: -3,
        }))?;
        Ok(Method {
            member: self.member.clone(),
            interface: Some(Arc::new(InterfaceCallsite {
                member: self.member.clone(),
                raw,
            })),
        })
    }
    /// Invoke an explicitly prepared fixed-arity interface callsite. Arguments
    /// must already have been evaluated and converted in Java operand order.
    pub fn invoke_interface(
        &self,
        receiver: Option<&JavaRef<'_>>,
        args: &[JavaArgument<'_>],
    ) -> Result<'vm, JavaValue<'vm>> {
        let callsite = self.interface.as_ref().ok_or(Error::Host(HostError {
            operation: "unprepared public interface callsite",
            code: -108,
        }))?;
        let values = arguments(args).map_err(Error::Host)?;
        let vm = self.member.vm;
        let mut value = ffi::Value::default();
        let mut error = ptr::null_mut();
        let status = unsafe {
            ffi::j2rjvm_interface_call(
                vm.handle()?,
                self.member.raw.as_ptr(),
                callsite.raw.as_ptr(),
                raw(receiver),
                values.as_ptr(),
                values.len() as i32,
                &mut value,
                &mut error,
            )
        };
        completion(vm, "checked public interface call", status, value, error)
    }
    pub fn return_kind(&self) -> ValueKind {
        kind(self.member.shape.result_kind)
    }
    pub fn parameter_count(&self) -> usize {
        self.member.shape.arity as usize
    }
    pub fn is_static(&self) -> bool {
        self.member.shape.is_static != 0
    }
    pub fn owner(&self) -> &JavaClass<'vm> {
        &self.member.owner
    }
    fn call(
        &self,
        mode: i32,
        receiver: Option<&JavaRef<'_>>,
        args: &[JavaArgument<'_>],
    ) -> Result<'vm, JavaValue<'vm>> {
        let values = arguments(args).map_err(|_| {
            Error::Host(HostError {
                operation: "JNI argument count",
                code: -1,
            })
        })?;
        let mut value = ffi::Value::default();
        let mut error = ptr::null_mut();
        let vm = self.member.vm;
        let status = unsafe {
            ffi::j2rjvm_member_call(
                vm.handle()?,
                self.member.raw.as_ptr(),
                mode,
                raw(receiver),
                values.as_ptr(),
                values.len() as i32,
                &mut value,
                &mut error,
            )
        };
        completion(vm, "checked JNI method call", status, value, error)
    }
    /// JNI owner-ID acquisition can initialize its class. Compiler call receipts
    /// must establish appropriate owner readiness. Interface instance calls are
    /// deliberately refused: explicitly prepare and invoke a public interface callsite.
    pub fn invoke_virtual(
        &self,
        receiver: Option<&JavaRef<'_>>,
        args: &[JavaArgument<'_>],
    ) -> Result<'vm, JavaValue<'vm>> {
        self.call(0, receiver, args)
    }
    pub fn invoke_nonvirtual(
        &self,
        receiver: Option<&JavaRef<'_>>,
        args: &[JavaArgument<'_>],
    ) -> Result<'vm, JavaValue<'vm>> {
        self.call(1, receiver, args)
    }
    pub fn invoke_static(&self, args: &[JavaArgument<'_>]) -> Result<'vm, JavaValue<'vm>> {
        self.call(2, None, args)
    }
}
impl<'vm> Constructor<'vm> {
    /// Direct JNI call with already evaluated arguments. For original Java new
    /// ordering, use begin_birth BEFORE evaluating arguments, then finish.
    pub fn new_object(&self, args: &[JavaArgument<'_>]) -> Result<'vm, JavaRef<'vm>> {
        let values = arguments(args).map_err(|_| {
            Error::Host(HostError {
                operation: "JNI argument count",
                code: -1,
            })
        })?;
        self.member
            .vm
            .required("direct JNI constructor", |vm, out, error| unsafe {
                ffi::j2rjvm_member_new(
                    vm,
                    self.member.raw.as_ptr(),
                    values.as_ptr(),
                    values.len() as i32,
                    out,
                    error,
                )
            })
    }
    pub fn begin_birth(&self) -> Result<'vm, BirthToken<'vm>> {
        let attachment = self.member.vm.attach_thread()?;
        let object = self.member.vm.required(
            "allocate opaque constructor birth",
            |vm, out, error| unsafe {
                ffi::j2rjvm_birth_begin(vm, self.member.raw.as_ptr(), out, error)
            },
        )?;
        Ok(BirthToken {
            object,
            member: self.member.clone(),
            attachment,
        })
    }
}
/// Unfinished actual JVM allocation. No reference accessor, Clone or Send/Sync.
/// The private attachment preserves one Java thread through argument evaluation.
/// Forgetting a token can leak resources, but exposes no unfinished JavaRef;
/// TLS-owned leases still protect VM shutdown on a Rust worker.
///
/// ```compile_fail
/// fn cannot_send_birth(token: java2rust_jvm::BirthToken<'_>) {
///     std::thread::scope(|scope| {scope.spawn(move || drop(token));});
/// }
/// ```
pub struct BirthToken<'vm> {
    object: JavaRef<'vm>,
    member: Arc<Member<'vm>>,
    attachment: ThreadScope<'vm>,
}
impl<'vm> BirthToken<'vm> {
    pub fn finish(self, args: &[JavaArgument<'_>]) -> Result<'vm, JavaRef<'vm>> {
        let values = arguments(args).map_err(|_| {
            Error::Host(HostError {
                operation: "JNI argument count",
                code: -1,
            })
        })?;
        self.member
            .vm
            .action("finish opaque actual constructor", |vm, error| unsafe {
                ffi::j2rjvm_birth_finish(
                    vm,
                    self.member.raw.as_ptr(),
                    self.object.raw(),
                    values.as_ptr(),
                    values.len() as i32,
                    error,
                )
            })?;
        let Self {
            object,
            member,
            attachment,
        } = self;
        drop(member);
        drop(attachment);
        Ok(object)
    }
}
impl<'vm> Field<'vm> {
    pub fn get_static(&self) -> Result<'vm, JavaValue<'vm>> {
        let mut value = ffi::Value::default();
        let mut error = ptr::null_mut();
        let status = unsafe {
            ffi::j2rjvm_static_get(
                self.vm.handle()?,
                &self.info,
                self.info.kind,
                &mut value,
                &mut error,
            )
        };
        completion(self.vm, "static field read", status, value, error)
    }
    pub fn set_static(&self, value: JavaArgument<'_>) -> Result<'vm, ()> {
        let value = value.native();
        self.vm.action("static field write", |vm, error| unsafe {
            ffi::j2rjvm_static_set(vm, &self.info, &value, error)
        })
    }
}

#[cfg(test)]
mod throwable_predicate_contracts {
    use super::*;
    fn u(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }
    #[test]
    fn checked_predicate_rejects_forged_class_and_nonthrowable_without_replacing_header() {
        let mut vm = Jvm::start("", true).unwrap();
        {
            let exception = vm
                .load_class(&u("java.lang.IllegalStateException"), false)
                .unwrap();
            let actual = vm.new_public_zero(&exception).unwrap();
            let retained = actual.clone();
            let text = vm.new_string(&u("invalid typed header")).unwrap();
            // Only this private test can construct a malformed Class token.
            // The C boundary must check it BEFORE using IsInstanceOf's jclass.
            let invalid_class = JavaClass(text.clone());
            assert!(
                matches!(vm.throwable_is_instance(&invalid_class,&actual),Err(Error::Host(error))if error.code==-4)
            );
            assert!(
                matches!(vm.throwable_is_instance(&exception,&text),Err(Error::Host(error))if error.code==-4)
            );
            let object = vm.load_class(&u("java.lang.Object"), false).unwrap();
            assert!(vm.throwable_is_instance(&object, &actual).unwrap());
            assert!(vm.same(Some(&actual), Some(&retained)).unwrap());
            let mut matches = 9;
            let mut error = ptr::null_mut();
            let status = unsafe {
                ffi::j2rjvm_throwable_is_instance(
                    vm.handle().unwrap(),
                    ptr::null_mut(),
                    raw(Some(&actual)),
                    &mut matches,
                    &mut error,
                )
            };
            assert_eq!(status, -4);
            assert_eq!(matches, 0);
            assert!(error.is_null());
        }
        vm.close().unwrap();
    }
}
