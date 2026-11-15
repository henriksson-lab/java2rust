/// A compiler-owned CharSequence capability. The common Object header does
/// not depend on text runtime types. Typed producers seal their Local/Sync
/// operation view inside the factory; casts check that view in the text group.
pub enum JavaErasedSequenceProjection {
    Unknown,
    Absent,
    Local(std::rc::Rc<dyn std::ops::Fn() -> Result<Box<dyn std::any::Any>, JavaException>>),
    Synchronized(JavaSyncErasedProjection<Box<dyn std::any::Any>>),
}
impl Clone for JavaErasedSequenceProjection {
    fn clone(&self) -> Self {
        match self {
            Self::Unknown => Self::Unknown,
            Self::Absent => Self::Absent,
            Self::Local(factory) => Self::Local(factory.clone()),
            Self::Synchronized(factory) => Self::Synchronized(factory.clone()),
        }
    }
}
impl std::fmt::Debug for JavaErasedSequenceProjection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unknown => "Unknown", Self::Absent => "Absent",
            Self::Local(_) => "Local", Self::Synchronized(_) => "Synchronized",
        })
    }
}
impl JavaErasedSequenceProjection {
    pub fn from_local_factory<F>(factory: F) -> Self
    where F: std::ops::Fn() -> Result<Box<dyn std::any::Any>, JavaException> + 'static {
        Self::Local(std::rc::Rc::new(factory))
    }
    pub fn type_test(&self) -> Option<bool> {
        match self {
            Self::Unknown => None,
            Self::Absent => Some(false),
            Self::Local(_) => Some(true),
            Self::Synchronized(factory) => factory.type_test(),
        }
    }
    pub fn try_cast(&self) -> Option<Result<Box<dyn std::any::Any>, JavaException>> {
        match self {
            Self::Unknown => None,
            Self::Absent => Some(Err(JavaException::new("ClassCastException", "java.lang.CharSequence"))),
            Self::Local(factory) => Some(factory()),
            Self::Synchronized(factory) => factory.try_cast("java.lang.CharSequence"),
        }
    }
}
