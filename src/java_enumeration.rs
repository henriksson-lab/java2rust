/// One Java Enumeration reference. Copies share progress, while an Iterator
/// adapter has its own identity and delegates to that same checked cursor.
pub struct Enumeration<T = Box<dyn std::any::Any>> {
    cursor: JavaIterator<T>,
    identity: std::rc::Rc<()>,
}

impl<T> Clone for Enumeration<T> {
    fn clone(&self) -> Self {
        Self { cursor: self.cursor.clone(), identity: self.identity.clone() }
    }
}
impl<T> std::fmt::Debug for Enumeration<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Enumeration").field("identity", &self.java_reference_identity()).finish()
    }
}
impl<T> PartialEq for Enumeration<T> {
    fn eq(&self, other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.identity, &other.identity) }
}
impl<T> Eq for Enumeration<T> {}
impl<T> std::hash::Hash for Enumeration<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&(self.java_reference_identity() as usize), state);
    }
}
impl<T> JavaReferenceIdentity for Enumeration<T> {
    fn java_reference_identity(&self) -> *const () { std::rc::Rc::as_ptr(&self.identity).cast() }
}
impl<T> Default for Enumeration<T> {
    fn default() -> Self { Self::from_iterator(JavaIterator::new(Vec::<T>::new())) }
}
impl<T> Enumeration<T> {
    pub fn from_iterator(cursor: JavaIterator<T>) -> Self {
        Self { cursor, identity: std::rc::Rc::new(()) }
    }
    pub fn has_more_elements(&self) -> Result<bool, JavaException> { self.cursor.has_next_result() }
    pub fn next_element(&self) -> Result<T, JavaException> { self.cursor.clone().next_result() }
}
impl<T: 'static> Enumeration<T> {
    pub fn as_iterator(&self) -> JavaIterator<T> {
        let has = self.clone();
        let next = self.clone();
        JavaIterator::new_live(
            move || has.has_more_elements(),
            move || next.next_element(),
            || Err(JavaException::new("UnsupportedOperationException", "Enumeration iterator does not support remove".to_string())),
        )
    }
}

// Platform cursor identity is independent of the standalone iterator storage
// kernel, which can be emitted without the Java object metadata protocol.
impl<T> JavaReferenceIdentity for JavaIterator<T> {
    fn java_reference_identity(&self) -> *const () { std::rc::Rc::as_ptr(&self.state).cast() }
}
