// Owned protocol transport is separate from the legacy borrowed/iterator API.
// Constructing this runtime value does not grant compiler admission: its birth
// factory must separately have the exact native Action/full Item proof.
pub trait JavaLocalManagedSpliteratorAccess<I: 'static, A: 'static, C: 'static>:
    JavaSpliteratorAccess<I, JavaLocalManagedSpliterator<I, A, C>, A, C>
{
    fn try_advance_owned_result(&self, sink: Option<JavaLocalStreamSink<I>>) -> Result<bool, JavaException>;
    fn for_each_remaining_owned_result(&self, sink: Option<JavaLocalStreamSink<I>>) -> Result<(), JavaException>;
}

pub struct JavaLocalManagedSpliterator<I: 'static, A: 'static, C: 'static> {
    source: std::rc::Rc<dyn JavaLocalManagedSpliteratorAccess<I, A, C>>,
}

/// Runtime schema equality is additional to the typed payload check. This
/// value is metadata, not original-Java authority: compiler admission must
/// separately validate its exact Item/Action/Comparator/domain contract.
#[derive(Clone, PartialEq, Eq)]
pub struct JavaLocalManagedSpliteratorSchema {
    semantic: String,
    physical: String,
}
impl JavaLocalManagedSpliteratorSchema {
    pub fn from_exact_contract(semantic: &str, physical: &str) -> Self {
        Self { semantic: semantic.to_owned(), physical: physical.to_owned() }
    }
}
struct JavaLocalManagedSpliteratorReceipt<I: 'static, A: 'static, C: 'static> {
    schema: JavaLocalManagedSpliteratorSchema,
    source: JavaLocalManagedSpliterator<I, A, C>,
}

impl<I: 'static, A: 'static, C: 'static> JavaLocalSpliterator<I, A, C> {
    /// None is Unknown. It is neither failed Java membership nor an adapter
    /// that may fail later when an otherwise valid ordinary provider runs.
    pub fn managed_projection(&self, schema: &JavaLocalManagedSpliteratorSchema) -> Option<JavaLocalManagedSpliterator<I, A, C>> {
        let receipt = self.managed_projection.as_ref()?.as_ref()
            .downcast_ref::<JavaLocalManagedSpliteratorReceipt<I, A, C>>()?;
        (receipt.schema == *schema).then(|| receipt.source.clone())
    }
}
impl<I: 'static, A: 'static, C: 'static> Clone for JavaLocalManagedSpliterator<I, A, C> {
    fn clone(&self) -> Self { Self { source: self.source.clone() } }
}
impl<I: 'static, A: 'static, C: 'static> JavaReferenceIdentity for JavaLocalManagedSpliterator<I, A, C> {
    fn java_reference_identity(&self) -> *const () { self.source.as_ref().java_reference_identity() }
}
impl<I: 'static, A: 'static, C: 'static> JavaLocalManagedSpliterator<I, A, C> {
    /// Expose the real ordinary Action ABI without requiring every public
    /// ingress to have an owned channel. The positive payload captures the
    /// preceding managed source, never the new public facade itself.
    pub fn as_public_read_view(&self, schema: &JavaLocalManagedSpliteratorSchema) -> JavaLocalSpliterator<I, A, C> {
        let mut view = JavaLocalSpliterator::from_provider(JavaLocalManagedSpliteratorPublicRead {
            source: self.clone(), schema: schema.clone(),
        });
        view.managed_projection = Some(std::rc::Rc::new(JavaLocalManagedSpliteratorReceipt {
            schema: schema.clone(), source: self.clone(),
        }));
        view
    }
    /// Direct compiler-provider birth. Its Split carrier is already this
    /// managed schema and its owning methods are an actual trait obligation.
    /// This never relabels an iterator or a Plain provider's return ABI.
    pub fn from_provider<P>(provider: P) -> Self
    where P: JavaLocalManagedSpliteratorAccess<I, A, C> {
        Self { source: std::rc::Rc::new(provider) }
    }
    /// The factory is a total, pure owning-header adapter Sink<I> -> A, never
    /// an erased-input callback stub. Its body must actually deliver every I.
    pub fn from_write_source<F>(source: JavaLocalSpliterator<I, A, C>, factory: F) -> Self
    where F: std::ops::Fn(JavaLocalStreamSink<I>) -> A + 'static {
        Self::from_birth(source, std::rc::Rc::new(factory))
    }
    fn from_birth(source: JavaLocalSpliterator<I, A, C>, factory: std::rc::Rc<dyn std::ops::Fn(JavaLocalStreamSink<I>) -> A>) -> Self {
        Self { source: std::rc::Rc::new(JavaLocalManagedSpliteratorBirth { source, factory }) }
    }
    /// Change only the public Action view through a total owning conversion.
    /// The independently owned typed producer channel is retained unchanged.
    /// No cache retains user actions or creates a view -> callback -> view cycle.
    pub fn project_action<B: 'static, F>(&self, project: F) -> JavaLocalManagedSpliterator<I, B, C>
    where F: std::ops::Fn(B) -> A + 'static {
        self.project_action_shared(std::rc::Rc::new(project))
    }
    fn project_action_shared<B: 'static>(&self, project: std::rc::Rc<dyn std::ops::Fn(B) -> A>) -> JavaLocalManagedSpliterator<I, B, C> {
        JavaLocalManagedSpliterator { source: std::rc::Rc::new(JavaLocalManagedSpliteratorProjection { source: self.clone(), project }) }
    }
    /// A typed public Action can use the guaranteed owning producer channel;
    /// this never manufactures an Any-accepting facade for a typed-only sink.
    pub fn project_write_action<B: 'static, F>(&self, sink: F) -> JavaLocalManagedSpliterator<I, B, C>
    where F: std::ops::Fn(B) -> JavaLocalStreamSink<I> + 'static {
        self.project_write_shared(std::rc::Rc::new(sink))
    }
    fn project_write_shared<B: 'static>(&self, sink: std::rc::Rc<dyn std::ops::Fn(B) -> JavaLocalStreamSink<I>>) -> JavaLocalManagedSpliterator<I, B, C> {
        JavaLocalManagedSpliterator { source: std::rc::Rc::new(JavaLocalManagedSpliteratorWriteProjection { source: self.clone(), sink }) }
    }
    pub fn try_advance_result(&self, action: Option<A>) -> Result<bool, JavaException> { self.source.try_advance_result(action) }
    pub fn for_each_remaining_result(&self, action: Option<A>) -> Result<(), JavaException> { self.source.for_each_remaining_result(action) }
    pub fn try_split_result(&self) -> Result<Option<Self>, JavaException> { self.source.try_split_result() }
    pub fn try_advance_owned_result(&self, sink: Option<JavaLocalStreamSink<I>>) -> Result<bool, JavaException> { self.source.try_advance_owned_result(sink) }
    pub fn for_each_remaining_owned_result(&self, sink: Option<JavaLocalStreamSink<I>>) -> Result<(), JavaException> { self.source.for_each_remaining_owned_result(sink) }
    pub fn estimate_size_result(&self) -> Result<i64, JavaException> { self.source.estimate_size_result() }
    pub fn characteristics_result(&self) -> Result<i32, JavaException> { self.source.characteristics_result() }
    pub fn get_comparator_result(&self) -> Result<Option<C>, JavaException> { self.source.get_comparator_result() }
    pub fn exact_size_if_known_result(&self) -> Result<i64, JavaException> { self.source.exact_size_if_known_result() }
    pub fn has_characteristics_result(&self, bits: i32) -> Result<bool, JavaException> { self.source.has_characteristics_result(bits) }
    pub fn original_reference(&self) -> Box<dyn std::any::Any> { self.source.original_reference() }
    pub fn erased_reference(&self) -> Option<Box<dyn std::any::Any>> { self.source.erased_reference() }
    pub fn project_item_from_erased(&self, value: Option<&dyn std::any::Any>) -> Option<I> { self.source.project_item_from_erased(value) }
    /// This is the owning protocol handoff, not factory admission for arbitrary
    /// READ facades. SORTED comparator inspection has the JDK eager boundary;
    /// exact size and all element work stay late and use source overrides.
    pub fn into_owned_traversal_result(self) -> Result<JavaLocalStreamTraversal<I>, JavaException> {
        let mut flags = self.characteristics_result()?;
        if flags & 0x0004 != 0 && self.get_comparator_result()?.is_some() { flags &= !0x0004; }
        let exact = self.clone(); let advance = self.clone(); let bulk = self;
        Ok(JavaLocalStreamTraversal::from_operations(flags,
            move || exact.exact_size_if_known_result().map(|size| if size >= 0 { Some(size) } else { None }),
            move |sink| advance.try_advance_owned_result(Some(sink)),
            move |sink| bulk.for_each_remaining_owned_result(Some(sink))))
    }
}

struct JavaLocalManagedSpliteratorPublicRead<I: 'static, A: 'static, C: 'static> {
    source: JavaLocalManagedSpliterator<I, A, C>,
    schema: JavaLocalManagedSpliteratorSchema,
}
impl<I: 'static, A: 'static, C: 'static> JavaReferenceIdentity for JavaLocalManagedSpliteratorPublicRead<I, A, C> {
    fn java_reference_identity(&self) -> *const () { self.source.java_reference_identity() }
}
impl<I: 'static, A: 'static, C: 'static> JavaSpliteratorAccess<I, JavaLocalSpliterator<I, A, C>, A, C> for JavaLocalManagedSpliteratorPublicRead<I, A, C> {
    fn try_advance_result(&self, action: Option<A>) -> Result<bool, JavaException> { self.source.try_advance_result(action) }
    fn for_each_remaining_result(&self, action: Option<A>) -> Result<(), JavaException> { self.source.for_each_remaining_result(action) }
    fn try_split_result(&self) -> Result<Option<JavaLocalSpliterator<I, A, C>>, JavaException> {
        self.source.try_split_result().map(|child| child.map(|child| child.as_public_read_view(&self.schema)))
    }
    fn estimate_size_result(&self) -> Result<i64, JavaException> { self.source.estimate_size_result() }
    fn characteristics_result(&self) -> Result<i32, JavaException> { self.source.characteristics_result() }
    fn get_comparator_result(&self) -> Result<Option<C>, JavaException> { self.source.get_comparator_result() }
    fn exact_size_if_known_result(&self) -> Result<i64, JavaException> { self.source.exact_size_if_known_result() }
    fn has_characteristics_result(&self, bits: i32) -> Result<bool, JavaException> { self.source.has_characteristics_result(bits) }
    fn project_item_from_erased(&self, value: Option<&dyn std::any::Any>) -> Option<I> { self.source.project_item_from_erased(value) }
    fn original_reference(&self) -> Box<dyn std::any::Any> { self.source.original_reference() }
    fn erased_reference(&self) -> Option<Box<dyn std::any::Any>> { self.source.erased_reference() }
}

struct JavaLocalManagedSpliteratorBirth<I: 'static, A: 'static, C: 'static> {
    source: JavaLocalSpliterator<I, A, C>,
    factory: std::rc::Rc<dyn std::ops::Fn(JavaLocalStreamSink<I>) -> A>,
}
impl<I: 'static, A: 'static, C: 'static> JavaReferenceIdentity for JavaLocalManagedSpliteratorBirth<I, A, C> {
    fn java_reference_identity(&self) -> *const () { self.source.java_reference_identity() }
}
impl<I: 'static, A: 'static, C: 'static> JavaSpliteratorAccess<I, JavaLocalManagedSpliterator<I, A, C>, A, C> for JavaLocalManagedSpliteratorBirth<I, A, C> {
    fn try_advance_result(&self, action: Option<A>) -> Result<bool, JavaException> { self.source.try_advance_result(action) }
    fn for_each_remaining_result(&self, action: Option<A>) -> Result<(), JavaException> { self.source.for_each_remaining_result(action) }
    fn try_split_result(&self) -> Result<Option<JavaLocalManagedSpliterator<I, A, C>>, JavaException> {
        self.source.try_split_result().map(|child| child.map(|child| JavaLocalManagedSpliterator::from_birth(child, self.factory.clone())))
    }
    fn estimate_size_result(&self) -> Result<i64, JavaException> { self.source.estimate_size_result() }
    fn characteristics_result(&self) -> Result<i32, JavaException> { self.source.characteristics_result() }
    fn get_comparator_result(&self) -> Result<Option<C>, JavaException> { self.source.get_comparator_result() }
    fn exact_size_if_known_result(&self) -> Result<i64, JavaException> { self.source.exact_size_if_known_result() }
    fn has_characteristics_result(&self, bits: i32) -> Result<bool, JavaException> { self.source.has_characteristics_result(bits) }
    fn original_reference(&self) -> Box<dyn std::any::Any> { self.source.original_reference() }
    fn erased_reference(&self) -> Option<Box<dyn std::any::Any>> { self.source.erased_reference() }
    fn project_item_from_erased(&self, value: Option<&dyn std::any::Any>) -> Option<I> { self.source.project_item_from_erased(value) }
}
impl<I: 'static, A: 'static, C: 'static> JavaLocalManagedSpliteratorAccess<I, A, C> for JavaLocalManagedSpliteratorBirth<I, A, C> {
    fn try_advance_owned_result(&self, sink: Option<JavaLocalStreamSink<I>>) -> Result<bool, JavaException> {
        self.source.try_advance_result(sink.map(|sink| (self.factory)(sink)))
    }
    fn for_each_remaining_owned_result(&self, sink: Option<JavaLocalStreamSink<I>>) -> Result<(), JavaException> {
        self.source.for_each_remaining_result(sink.map(|sink| (self.factory)(sink)))
    }
}

struct JavaLocalManagedSpliteratorProjection<I: 'static, A: 'static, B: 'static, C: 'static> {
    source: JavaLocalManagedSpliterator<I, A, C>,
    project: std::rc::Rc<dyn std::ops::Fn(B) -> A>,
}
impl<I: 'static, A: 'static, B: 'static, C: 'static> JavaReferenceIdentity for JavaLocalManagedSpliteratorProjection<I, A, B, C> {
    fn java_reference_identity(&self) -> *const () { self.source.java_reference_identity() }
}
impl<I: 'static, A: 'static, B: 'static, C: 'static> JavaSpliteratorAccess<I, JavaLocalManagedSpliterator<I, B, C>, B, C> for JavaLocalManagedSpliteratorProjection<I, A, B, C> {
    fn try_advance_result(&self, action: Option<B>) -> Result<bool, JavaException> { self.source.try_advance_result(action.map(|action| (self.project)(action))) }
    fn for_each_remaining_result(&self, action: Option<B>) -> Result<(), JavaException> { self.source.for_each_remaining_result(action.map(|action| (self.project)(action))) }
    fn try_split_result(&self) -> Result<Option<JavaLocalManagedSpliterator<I, B, C>>, JavaException> {
        self.source.try_split_result().map(|child| child.map(|child| child.project_action_shared(self.project.clone())))
    }
    fn estimate_size_result(&self) -> Result<i64, JavaException> { self.source.estimate_size_result() }
    fn characteristics_result(&self) -> Result<i32, JavaException> { self.source.characteristics_result() }
    fn get_comparator_result(&self) -> Result<Option<C>, JavaException> { self.source.get_comparator_result() }
    fn exact_size_if_known_result(&self) -> Result<i64, JavaException> { self.source.exact_size_if_known_result() }
    fn has_characteristics_result(&self, bits: i32) -> Result<bool, JavaException> { self.source.has_characteristics_result(bits) }
    fn original_reference(&self) -> Box<dyn std::any::Any> { self.source.original_reference() }
    fn erased_reference(&self) -> Option<Box<dyn std::any::Any>> { self.source.erased_reference() }
    fn project_item_from_erased(&self, value: Option<&dyn std::any::Any>) -> Option<I> { self.source.project_item_from_erased(value) }
}
impl<I: 'static, A: 'static, B: 'static, C: 'static> JavaLocalManagedSpliteratorAccess<I, B, C> for JavaLocalManagedSpliteratorProjection<I, A, B, C> {
    fn try_advance_owned_result(&self, sink: Option<JavaLocalStreamSink<I>>) -> Result<bool, JavaException> { self.source.try_advance_owned_result(sink) }
    fn for_each_remaining_owned_result(&self, sink: Option<JavaLocalStreamSink<I>>) -> Result<(), JavaException> { self.source.for_each_remaining_owned_result(sink) }
}

struct JavaLocalManagedSpliteratorWriteProjection<I: 'static, A: 'static, B: 'static, C: 'static> {
    source: JavaLocalManagedSpliterator<I, A, C>,
    sink: std::rc::Rc<dyn std::ops::Fn(B) -> JavaLocalStreamSink<I>>,
}
impl<I: 'static, A: 'static, B: 'static, C: 'static> JavaReferenceIdentity for JavaLocalManagedSpliteratorWriteProjection<I, A, B, C> {
    fn java_reference_identity(&self) -> *const () { self.source.java_reference_identity() }
}
impl<I: 'static, A: 'static, B: 'static, C: 'static> JavaSpliteratorAccess<I, JavaLocalManagedSpliterator<I, B, C>, B, C> for JavaLocalManagedSpliteratorWriteProjection<I, A, B, C> {
    fn try_advance_result(&self, action: Option<B>) -> Result<bool, JavaException> { self.source.try_advance_owned_result(action.map(|action| (self.sink)(action))) }
    fn for_each_remaining_result(&self, action: Option<B>) -> Result<(), JavaException> { self.source.for_each_remaining_owned_result(action.map(|action| (self.sink)(action))) }
    fn try_split_result(&self) -> Result<Option<JavaLocalManagedSpliterator<I, B, C>>, JavaException> {
        self.source.try_split_result().map(|child| child.map(|child| child.project_write_shared(self.sink.clone())))
    }
    fn estimate_size_result(&self) -> Result<i64, JavaException> { self.source.estimate_size_result() }
    fn characteristics_result(&self) -> Result<i32, JavaException> { self.source.characteristics_result() }
    fn get_comparator_result(&self) -> Result<Option<C>, JavaException> { self.source.get_comparator_result() }
    fn exact_size_if_known_result(&self) -> Result<i64, JavaException> { self.source.exact_size_if_known_result() }
    fn has_characteristics_result(&self, bits: i32) -> Result<bool, JavaException> { self.source.has_characteristics_result(bits) }
    fn original_reference(&self) -> Box<dyn std::any::Any> { self.source.original_reference() }
    fn erased_reference(&self) -> Option<Box<dyn std::any::Any>> { self.source.erased_reference() }
    fn project_item_from_erased(&self, value: Option<&dyn std::any::Any>) -> Option<I> { self.source.project_item_from_erased(value) }
}
impl<I: 'static, A: 'static, B: 'static, C: 'static> JavaLocalManagedSpliteratorAccess<I, B, C> for JavaLocalManagedSpliteratorWriteProjection<I, A, B, C> {
    fn try_advance_owned_result(&self, sink: Option<JavaLocalStreamSink<I>>) -> Result<bool, JavaException> { self.source.try_advance_owned_result(sink) }
    fn for_each_remaining_owned_result(&self, sink: Option<JavaLocalStreamSink<I>>) -> Result<(), JavaException> { self.source.for_each_remaining_owned_result(sink) }
}

impl<I: 'static> JavaStream<I> {
    /// Owned Local entry point only. Native compiler factory admission still
    /// requires the original owner, full Item/Action and birth transport proof.
    /// There is no ignored parallel boolean or conversion from a legacy view.
    pub fn from_local_managed_spliterator_result<A: 'static,C: 'static>(source: Option<JavaLocalManagedSpliterator<I,A,C>>) -> Result<Self,JavaException> {
        let source=source.ok_or_else(||JavaException::from_constructor("NullPointerException",None::<JavaExceptionText>,None))?;
        Ok(Self::from_owned_traversal(source.into_owned_traversal_result()?))
    }
}
