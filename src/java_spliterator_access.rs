/// Checked source Spliterator operations over their actual physical slots.
///
/// `Action` is the selected native callback carrier, which can differ from
/// `Consumer<Item>`. `Comparator` is independently selected from the source
/// method's result ABI. Compiler adapters must supply those exact types.
/// Methods receive the original action value, including null, without an
/// eager check or a replacement callback. Implementations release source
/// field guards before invoking any Java operation or action.
pub trait JavaSpliteratorAccess<Item, SplitCarrier, Action, Comparator = Box<dyn std::any::Any>>:
    JavaReferenceIdentity + 'static
{
    fn try_advance_result(&self, action: Option<Action>) -> Result<bool, JavaException>;
    fn for_each_remaining_result(&self, action: Option<Action>) -> Result<(), JavaException>;
    fn try_split_result(&self) -> Result<Option<SplitCarrier>, JavaException>;
    fn estimate_size_result(&self) -> Result<i64, JavaException>;
    fn characteristics_result(&self) -> Result<i32, JavaException>;
    fn get_comparator_result(&self) -> Result<Option<Comparator>, JavaException>;

    /// Source overrides must override this operation too; do not silently
    /// replace a selected Java override with the interface default.
    fn exact_size_if_known_result(&self) -> Result<i64, JavaException> {
        if self.characteristics_result()? & 0x0040 != 0 {
            self.estimate_size_result()
        } else {
            Ok(-1)
        }
    }

    fn has_characteristics_result(&self, bits: i32) -> Result<bool, JavaException> {
        Ok(self.characteristics_result()? & bits == bits)
    }

    /// Positive typed item transport only. None means Unknown, never a Java
    /// failed cast. For nullable Item, Some(None) is the known Java null.
    fn project_item_from_erased(&self, _value: Option<&dyn std::any::Any>) -> Option<Item> {
        None
    }

    /// Copy the original owning Java header, never this adapter's allocation.
    /// This hook performs reference copying only and must not call Java code.
    fn original_reference(&self) -> Box<dyn std::any::Any>;

    /// Optional complete compiler-owned Object transport, including existing
    /// capabilities. None means that no such transport was provided; it is
    /// not evidence of Java nonmembership and must not create a fresh owner.
    fn erased_reference(&self) -> Option<Box<dyn std::any::Any>> {
        None
    }
}

/// An owning local view of the same original Java Spliterator. The provider,
/// not the facade, owns cursor state, split construction and action adaptation.
/// No mutable borrow of the provider is held while Java callbacks execute.
pub struct JavaLocalSpliterator<Item, Action, Comparator = Box<dyn std::any::Any>> {
    // Optional positive transport, created only from an actual managed
    // provider. Ordinary providers never acquire it by matching Item alone.
    managed_projection: Option<std::rc::Rc<dyn std::any::Any>>,
    source: std::rc::Rc<
        dyn JavaSpliteratorAccess<
                Item,
                JavaLocalSpliterator<Item, Action, Comparator>,
                Action,
                Comparator,
            >,
    >,
}

impl<Item, Action, Comparator> Clone for JavaLocalSpliterator<Item, Action, Comparator> {
    fn clone(&self) -> Self {
        Self {
            source: self.source.clone(),
            managed_projection: self.managed_projection.clone(),
        }
    }
}

impl<Item: 'static, Action: 'static, Comparator: 'static>
    JavaLocalSpliterator<Item, Action, Comparator>
{
    pub fn from_provider<P>(provider: P) -> Self
    where
        P: JavaSpliteratorAccess<Item, Self, Action, Comparator>,
    {
        Self {
            source: std::rc::Rc::new(provider),
            managed_projection: None,
        }
    }

    pub fn from_shared_provider(
        provider: std::rc::Rc<dyn JavaSpliteratorAccess<Item, Self, Action, Comparator>>,
    ) -> Self {
        Self { source: provider, managed_projection: None }
    }

    pub fn try_advance_result(&self, action: Option<Action>) -> Result<bool, JavaException> {
        self.source.as_ref().try_advance_result(action)
    }
    pub fn for_each_remaining_result(&self, action: Option<Action>) -> Result<(), JavaException> {
        self.source.as_ref().for_each_remaining_result(action)
    }
    pub fn try_split_result(&self) -> Result<Option<Self>, JavaException> {
        self.source.as_ref().try_split_result()
    }
    pub fn estimate_size_result(&self) -> Result<i64, JavaException> {
        self.source.as_ref().estimate_size_result()
    }
    pub fn characteristics_result(&self) -> Result<i32, JavaException> {
        self.source.as_ref().characteristics_result()
    }
    pub fn get_comparator_result(&self) -> Result<Option<Comparator>, JavaException> {
        self.source.as_ref().get_comparator_result()
    }
    pub fn exact_size_if_known_result(&self) -> Result<i64, JavaException> {
        self.source.as_ref().exact_size_if_known_result()
    }
    pub fn has_characteristics_result(&self, bits: i32) -> Result<bool, JavaException> {
        self.source.as_ref().has_characteristics_result(bits)
    }
    pub fn project_item_from_erased(&self, value: Option<&dyn std::any::Any>) -> Option<Item> {
        self.source.as_ref().project_item_from_erased(value)
    }
    pub fn original_reference(&self) -> Box<dyn std::any::Any> {
        self.source.as_ref().original_reference()
    }
    pub fn erased_reference(&self) -> Option<Box<dyn std::any::Any>> {
        self.source.as_ref().erased_reference()
    }
    pub fn java_reference_identity(&self) -> *const () {
        // Rc itself implements reference identity for its allocation. Query
        // the provider explicitly so the view retains the Java origin id.
        self.source.as_ref().java_reference_identity()
    }
}

impl<Item: 'static, Action: 'static, Comparator: 'static> JavaReferenceIdentity
    for JavaLocalSpliterator<Item, Action, Comparator>
{
    fn java_reference_identity(&self) -> *const () {
        JavaLocalSpliterator::java_reference_identity(self)
    }
}

/// A transferable provider view. Only the provider allocation is Send+Sync;
/// operation arguments and ephemeral results keep their own physical domains.
/// There is deliberately no conversion from a local provider to this facade.
pub struct JavaSyncSpliterator<Item, Action, Comparator = Box<dyn std::any::Any>> {
    source: std::sync::Arc<
        dyn JavaSpliteratorAccess<
                Item,
                JavaSyncSpliterator<Item, Action, Comparator>,
                Action,
                Comparator,
            > + ::std::marker::Send
            + ::std::marker::Sync,
    >,
}

impl<Item, Action, Comparator> Clone for JavaSyncSpliterator<Item, Action, Comparator> {
    fn clone(&self) -> Self {
        Self {
            source: self.source.clone(),
        }
    }
}

impl<Item: 'static, Action: 'static, Comparator: 'static>
    JavaSyncSpliterator<Item, Action, Comparator>
{
    pub fn from_provider<P>(provider: P) -> Self
    where
        P: JavaSpliteratorAccess<Item, Self, Action, Comparator> + ::std::marker::Send + ::std::marker::Sync,
    {
        Self {
            source: std::sync::Arc::new(provider),
        }
    }

    pub fn from_shared_provider(
        provider: std::sync::Arc<
            dyn JavaSpliteratorAccess<Item, Self, Action, Comparator> + ::std::marker::Send + ::std::marker::Sync,
        >,
    ) -> Self {
        Self { source: provider }
    }

    pub fn try_advance_result(&self, action: Option<Action>) -> Result<bool, JavaException> {
        self.source.as_ref().try_advance_result(action)
    }
    pub fn for_each_remaining_result(&self, action: Option<Action>) -> Result<(), JavaException> {
        self.source.as_ref().for_each_remaining_result(action)
    }
    pub fn try_split_result(&self) -> Result<Option<Self>, JavaException> {
        self.source.as_ref().try_split_result()
    }
    pub fn estimate_size_result(&self) -> Result<i64, JavaException> {
        self.source.as_ref().estimate_size_result()
    }
    pub fn characteristics_result(&self) -> Result<i32, JavaException> {
        self.source.as_ref().characteristics_result()
    }
    pub fn get_comparator_result(&self) -> Result<Option<Comparator>, JavaException> {
        self.source.as_ref().get_comparator_result()
    }
    pub fn exact_size_if_known_result(&self) -> Result<i64, JavaException> {
        self.source.as_ref().exact_size_if_known_result()
    }
    pub fn has_characteristics_result(&self, bits: i32) -> Result<bool, JavaException> {
        self.source.as_ref().has_characteristics_result(bits)
    }
    pub fn project_item_from_erased(&self, value: Option<&dyn std::any::Any>) -> Option<Item> {
        self.source.as_ref().project_item_from_erased(value)
    }
    pub fn original_reference(&self) -> Box<dyn std::any::Any> {
        self.source.as_ref().original_reference()
    }
    pub fn erased_reference(&self) -> Option<Box<dyn std::any::Any>> {
        self.source.as_ref().erased_reference()
    }
    pub fn java_reference_identity(&self) -> *const () {
        self.source.as_ref().java_reference_identity()
    }
}

impl<Item: 'static, Action: 'static, Comparator: 'static> JavaReferenceIdentity
    for JavaSyncSpliterator<Item, Action, Comparator>
{
    fn java_reference_identity(&self) -> *const () {
        JavaSyncSpliterator::java_reference_identity(self)
    }
}
