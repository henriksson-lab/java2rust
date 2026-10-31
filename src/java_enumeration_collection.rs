/// Collection-backed constructors belong beside the retained collection
/// runtime. The core Enumeration cursor has no dependency on these backings.
impl<T: 'static> Enumeration<T> {
    /// Retain the original live collection cursor and structural modification
    /// checks. Only canonical reference copies run under collection loans.
    pub fn from_collection_with_copy_result<B, H>(
        source: Option<&H>, copy: fn(&T) -> T,
    ) -> Result<Self, JavaException>
    where B: JavaNativeCollectionBacking<T> + 'static,
          H: JavaSharedAllocationAccess<Value = JavaNativeCollectionStorage<T, B>> + 'static,
    {
        let source = source.ok_or_else(|| JavaException::new("NullPointerException", "Java null collection".to_string()))?;
        java_native_collection_iterator_with_copy_result(source, copy).map(Self::from_iterator)
    }

    pub fn from_collection_result<B, H>(source: Option<&H>) -> Result<Self, JavaException>
    where T: Clone, B: JavaNativeCollectionBacking<T> + 'static,
          H: JavaSharedAllocationAccess<Value = JavaNativeCollectionStorage<T, B>> + 'static,
    {
        Self::from_collection_with_copy_result(source, Clone::clone)
    }
}
