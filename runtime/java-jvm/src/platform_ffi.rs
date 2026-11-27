use super::{Raw, ffi::Vm};
#[repr(C)]
pub struct Member {
    _private: [u8; 0],
}
#[repr(C)]
pub struct InterfaceCallsite {
    _private: [u8; 0],
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union Payload {
    pub i: i32,
    pub z: u8,
    pub c: u16,
    pub d: f64,
    pub reference: Raw,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Value {
    pub kind: i32,
    pub payload: Payload,
}
impl Default for Value {
    fn default() -> Self {
        Self {
            kind: 0,
            payload: Payload {
                reference: std::ptr::null_mut(),
            },
        }
    }
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct Shape {
    pub result_kind: i32,
    pub arity: i32,
    pub is_static: i32,
    pub is_interface: i32,
    pub is_abstract: i32,
    pub is_private: i32,
}
unsafe extern "C" {
    pub fn j2rjvm_throwable_is_instance(
        vm: *mut Vm,
        class: Raw,
        throwable: Raw,
        result: *mut i32,
        error: *mut Raw,
    ) -> i32;
    pub fn j2rjvm_member_lookup(
        vm: *mut Vm,
        owner: Raw,
        name: Raw,
        descriptor: Raw,
        ctor: i32,
        out: *mut *mut Member,
        shape: *mut Shape,
        error: *mut Raw,
    ) -> i32;
    pub fn j2rjvm_member_drop(vm: *mut Vm, member: *mut Member) -> i32;
    pub fn j2rjvm_member_call(
        vm: *mut Vm,
        member: *const Member,
        mode: i32,
        receiver: Raw,
        args: *const Value,
        count: i32,
        out: *mut Value,
        error: *mut Raw,
    ) -> i32;
    pub fn j2rjvm_interface_prepare(
        vm: *mut Vm,
        member: *const Member,
        out: *mut *mut InterfaceCallsite,
        error: *mut Raw,
    ) -> i32;
    pub fn j2rjvm_interface_drop(vm: *mut Vm, callsite: *mut InterfaceCallsite) -> i32;
    pub fn j2rjvm_interface_call(
        vm: *mut Vm,
        member: *const Member,
        callsite: *const InterfaceCallsite,
        receiver: Raw,
        args: *const Value,
        count: i32,
        out: *mut Value,
        error: *mut Raw,
    ) -> i32;
    pub fn j2rjvm_member_new(
        vm: *mut Vm,
        member: *const Member,
        args: *const Value,
        count: i32,
        out: *mut Raw,
        error: *mut Raw,
    ) -> i32;
    pub fn j2rjvm_birth_begin(
        vm: *mut Vm,
        member: *const Member,
        out: *mut Raw,
        error: *mut Raw,
    ) -> i32;
    pub fn j2rjvm_birth_finish(
        vm: *mut Vm,
        member: *const Member,
        receiver: Raw,
        args: *const Value,
        count: i32,
        error: *mut Raw,
    ) -> i32;
    pub fn j2rjvm_static_get(
        vm: *mut Vm,
        field: *const super::ffi::FieldInfo,
        kind: i32,
        out: *mut Value,
        error: *mut Raw,
    ) -> i32;
    pub fn j2rjvm_static_set(
        vm: *mut Vm,
        field: *const super::ffi::FieldInfo,
        value: *const Value,
        error: *mut Raw,
    ) -> i32;
    pub fn j2rjvm_array_length(vm: *mut Vm, array: Raw, out: *mut i32, error: *mut Raw) -> i32;
    pub fn j2rjvm_char_array_new(vm: *mut Vm, count: i32, out: *mut Raw, error: *mut Raw) -> i32;
    pub fn j2rjvm_char_array_get(
        vm: *mut Vm,
        array: Raw,
        index: i32,
        out: *mut u16,
        error: *mut Raw,
    ) -> i32;
    pub fn j2rjvm_char_array_set(
        vm: *mut Vm,
        array: Raw,
        index: i32,
        value: u16,
        error: *mut Raw,
    ) -> i32;
    pub fn j2rjvm_object_array_new(
        vm: *mut Vm,
        component: Raw,
        count: i32,
        initial: Raw,
        out: *mut Raw,
        error: *mut Raw,
    ) -> i32;
    pub fn j2rjvm_object_array_get(
        vm: *mut Vm,
        array: Raw,
        index: i32,
        out: *mut Raw,
        error: *mut Raw,
    ) -> i32;
    pub fn j2rjvm_object_array_set(
        vm: *mut Vm,
        array: Raw,
        index: i32,
        value: Raw,
        error: *mut Raw,
    ) -> i32;
}
