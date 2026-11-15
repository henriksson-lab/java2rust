/// Length of one already non-null Java array. This interface says nothing
/// about element erasure, cloning, stores, component classes or Send/Sync.
pub trait JavaArrayRootQuery {
    fn java_array_root_length(&self) -> i32;
}
impl<T> JavaArrayRootQuery for Vec<T> {
    fn java_array_root_length(&self)->i32 {self.len() as i32}
}
impl<T> JavaArrayRootQuery for [T] {
    fn java_array_root_length(&self)->i32 {self.len() as i32}
}
impl<Q:JavaArrayRootQuery+?Sized> JavaArrayRootQuery for &Q {
    fn java_array_root_length(&self)->i32 {Q::java_array_root_length(*self)}
}
impl<Q:JavaArrayRootQuery+?Sized> JavaArrayRootQuery for &mut Q {
    fn java_array_root_length(&self)->i32 {Q::java_array_root_length(&**self)}
}
impl<Q:JavaArrayRootQuery+?Sized> JavaArrayRootQuery for std::rc::Rc<Q> {
    fn java_array_root_length(&self)->i32 {Q::java_array_root_length(self.as_ref())}
}
impl<Q:JavaArrayRootQuery+?Sized> JavaArrayRootQuery for std::sync::Arc<Q> {
    fn java_array_root_length(&self)->i32 {Q::java_array_root_length(self.as_ref())}
}
impl<T> JavaArrayRootQuery for std::cell::RefCell<Vec<T>> {
    fn java_array_root_length(&self)->i32 {self.borrow().len() as i32}
}
impl<T> JavaArrayRootQuery for std::sync::Mutex<Vec<T>> {
    fn java_array_root_length(&self)->i32 {self.lock().unwrap_or_else(|poisoned|poisoned.into_inner()).len() as i32}
}

/// Sized operation adapter retains the original typed array root. The callback
/// reads only its length; no element conversion or retained payload loan exists.
pub struct JavaArrayRootQueryFn<F>(F);
impl<F:std::ops::Fn()->i32> JavaArrayRootQuery for JavaArrayRootQueryFn<F>{
    fn java_array_root_length(&self)->i32{(self.0)()}
}
pub fn java_array_root_query<'a,F:std::ops::Fn()->i32+'a>(operation:F)->Box<dyn JavaArrayRootQuery+'a>{
    Box::new(JavaArrayRootQueryFn(operation))
}
