// Owned native stream foundation. No compiler factory admission or legacy API replacement.

/// Complete original Java head Action transport. It is separate from the
/// internal sink identity used by stage caches; new stage sinks have no head.
#[derive(Clone)]
pub struct JavaLocalStreamHeadAction {
    identity: usize,
    reference: std::rc::Rc<dyn std::ops::Fn() -> Box<dyn std::any::Any>>,
}
impl JavaLocalStreamHeadAction {
    pub fn java_reference_identity(&self) -> *const () { self.identity as *const () }
    /// Pure owning-header copy supplied by compiler-owned native adapters.
    pub fn original_reference(&self) -> Box<dyn std::any::Any> { (self.reference)() }
}

pub struct JavaLocalStreamSink<T> {
    callback: std::rc::Rc<dyn std::ops::Fn(T) -> Result<(), JavaException> + 'static>,
    identity: std::rc::Rc<()>,
    head: Option<JavaLocalStreamHeadAction>,
}
impl<T> Clone for JavaLocalStreamSink<T> {
    fn clone(&self) -> Self {
        Self {
            callback: self.callback.clone(),
            identity: self.identity.clone(),
            head: self.head.clone(),
        }
    }
}
impl<T> JavaLocalStreamSink<T> {
    pub fn new<F>(callback: F) -> Self
    where
        F: std::ops::Fn(T) -> Result<(), JavaException> + 'static,
    {
        Self {
            callback: <std::rc::Rc<_>>::new(callback),
            identity: <std::rc::Rc<_>>::new(()),
            head: None,
        }
    }
    /// Only a direct Java head terminal installs the original Action. This
    /// never relabels the sink's internal identity or makes an erased callback.
    pub fn with_java_head_action<F>(mut self, identity: *const (), reference: F) -> Self
    where F: std::ops::Fn() -> Box<dyn std::any::Any> + 'static {
        if self.head.is_none() { self.head=Some(JavaLocalStreamHeadAction{identity:identity as usize,reference:std::rc::Rc::new(reference)}); }
        self
    }
    pub fn java_head_action(&self) -> Option<JavaLocalStreamHeadAction> { self.head.clone() }
    pub fn accept_result(&self, value: T) -> Result<(), JavaException> {
        (self.callback)(value)
    }
    pub fn java_reference_identity(&self) -> *const () {
        <std::rc::Rc<_>>::as_ptr(&self.identity)
    }
}

pub struct JavaSyncStreamSink<T> {
    callback: std::sync::Arc<dyn std::ops::Fn(T) -> Result<(), JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static>,
    identity: std::sync::Arc<()>,
}
impl<T> Clone for JavaSyncStreamSink<T> {
    fn clone(&self) -> Self {
        Self {
            callback: self.callback.clone(),
            identity: self.identity.clone(),
        }
    }
}
impl<T: 'static> JavaSyncStreamSink<T> {
    pub fn new<F>(callback: F) -> Self
    where
        F: std::ops::Fn(T) -> Result<(), JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
    {
        Self {
            callback: <std::sync::Arc<_>>::new(callback),
            identity: <std::sync::Arc<_>>::new(()),
        }
    }
    pub fn accept_result(&self, value: T) -> Result<(), JavaException> {
        (self.callback)(value)
    }
    pub fn java_reference_identity(&self) -> *const () {
        <std::sync::Arc<_>>::as_ptr(&self.identity)
    }
}

#[derive(Clone)]
struct JavaLocalStreamCounter(std::rc::Rc<std::cell::Cell<i64>>);
impl JavaLocalStreamCounter {
    fn new(value: i64) -> Self {
        Self(std::rc::Rc::new(std::cell::Cell::new(value)))
    }
    fn get(&self) -> i64 {
        self.0.get()
    }
    fn set(&self, value: i64) {
        self.0.set(value);
    }
    fn increment(&self) {
        self.0.set(self.0.get().wrapping_add(1));
    }
    fn take_one(&self) -> bool {
        let value = self.get();
        if value > 0 {
            self.set(value - 1);
            true
        } else {
            false
        }
    }
}
#[derive(Clone)]
struct JavaSyncStreamCounter(std::sync::Arc<std::sync::atomic::AtomicI64>);
impl JavaSyncStreamCounter {
    fn new(value: i64) -> Self {
        Self(std::sync::Arc::new(std::sync::atomic::AtomicI64::new(
            value,
        )))
    }
    fn get(&self) -> i64 {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
    fn set(&self, value: i64) {
        self.0.store(value, std::sync::atomic::Ordering::SeqCst);
    }
    fn increment(&self) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
    fn take_one(&self) -> bool {
        self.0
            .fetch_update(
                std::sync::atomic::Ordering::SeqCst,
                std::sync::atomic::Ordering::SeqCst,
                |value| (value > 0).then(|| value - 1),
            )
            .is_ok()
    }
}

/// Capture the original Java array allocation, not a snapshot of its values.
/// The cursor owns only a header and fixed bounds. Each element copy completes
/// before entering a Java callback, which may mutate a later array element.
pub fn java_owned_traversal_from_array<T, B>(values: B) -> JavaLocalStreamTraversal<T>
where T: Clone + 'static, B: JavaArrayReadInput<T> + 'static {
    let length = values.java_arrays_length().expect("non-null Java array stream");
    let values = std::rc::Rc::new(values);
    let position = std::rc::Rc::new(std::cell::Cell::new(0_usize));
    let size_position = position.clone();
    let advance_position = position.clone();
    let advance_values = values.clone();
    JavaLocalStreamTraversal::from_operations(
        // Arrays.spliterator: ORDERED | IMMUTABLE | SIZED | SUBSIZED.
        // IMMUTABLE describes the fixed array structure, not frozen elements.
        0x4450,
        move || Ok(Some((length - size_position.get()) as i64)),
        move |sink| {
            let index = advance_position.get();
            if index == length { return Ok(false); }
            advance_position.set(index + 1);
            let value = advance_values.java_arrays_element(index);
            sink.accept_result(value)?;
            Ok(true)
        },
        move |sink| {
            let start = position.replace(length);
            for index in start..length {
                let value = values.java_arrays_element(index);
                sink.accept_result(value)?;
            }
            Ok(())
        },
    )
}

/// The operation view already owns its Java header-copy codec. Fetch each
/// reference at traversal time; an erased Box payload needs no Clone bound.
pub fn java_owned_traversal_from_reference_array<V: JavaReferenceArrayAccess>(
    values: V,
) -> JavaLocalStreamTraversal<Option<Box<dyn std::any::Any>>> {
    let length = values.length();
    let position = std::rc::Rc::new(std::cell::Cell::new(0_i32));
    let size_position = position.clone();
    let advance_position = position.clone();
    let advance_values = values.clone();
    JavaLocalStreamTraversal::from_operations(
        0x4450,
        move || Ok(Some(i64::from(length - size_position.get()))),
        move |sink| {
            let index = advance_position.get();
            if index == length {
                return Ok(false);
            }
            advance_position.set(index + 1);
            let value = advance_values.get_result(index)?;
            sink.accept_result(value)?;
            Ok(true)
        },
        move |sink| {
            let start = position.replace(length);
            for index in start..length {
                let value = values.get_result(index)?;
                sink.accept_result(value)?;
            }
            Ok(())
        },
    )
}

// Cache complete wrappers, not identity-only relabels. A retained callback
// keeps its original downstream and per-wrapper delivery state. The small
// guard covers only native allocation/header copies, never Java callbacks.
struct JavaLocalStreamSinkCache<I, O> {
    entries: std::rc::Rc<
        std::cell::RefCell<
            std::collections::HashMap<
                usize,
                (
                    JavaLocalStreamSink<O>,
                    JavaLocalStreamSink<I>,
                    JavaLocalStreamCounter,
                ),
            >,
        >,
    >,
}
impl<I: 'static, O: 'static> JavaLocalStreamSinkCache<I, O> {
    fn new() -> Self {
        Self {
            entries: std::rc::Rc::new(std::cell::RefCell::new(std::collections::HashMap::new())),
        }
    }
    fn wrapper<F>(
        &self,
        sink: &JavaLocalStreamSink<O>,
        make: F,
    ) -> (JavaLocalStreamSink<I>, JavaLocalStreamCounter)
    where
        F: std::ops::FnOnce(JavaLocalStreamCounter, JavaLocalStreamSink<O>) -> JavaLocalStreamSink<I>,
    {
        let mut entries = self.entries.borrow_mut();
        let entry = entries
            .entry(sink.java_reference_identity() as usize)
            .or_insert_with(|| {
                let delivered = JavaLocalStreamCounter::new(0);
                (
                    sink.clone(),
                    make(delivered.clone(), sink.clone()),
                    delivered,
                )
            });
        (entry.1.clone(), entry.2.clone())
    }
}
impl<I, O> Clone for JavaLocalStreamSinkCache<I, O> {
    fn clone(&self) -> Self {
        Self {
            entries: self.entries.clone(),
        }
    }
}
struct JavaSyncStreamSinkCache<I, O> {
    entries: std::sync::Arc<
        std::sync::Mutex<
            std::collections::HashMap<
                usize,
                (
                    JavaSyncStreamSink<O>,
                    JavaSyncStreamSink<I>,
                    JavaSyncStreamCounter,
                ),
            >,
        >,
    >,
}
impl<I: 'static, O: 'static> JavaSyncStreamSinkCache<I, O> {
    fn new() -> Self {
        Self {
            entries: std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
        }
    }
    fn wrapper<F>(
        &self,
        sink: &JavaSyncStreamSink<O>,
        make: F,
    ) -> (JavaSyncStreamSink<I>, JavaSyncStreamCounter)
    where
        F: std::ops::FnOnce(JavaSyncStreamCounter, JavaSyncStreamSink<O>) -> JavaSyncStreamSink<I>,
    {
        let mut entries = self
            .entries
            .lock()
            .expect("Java stream wrapper cache poisoned");
        let entry = entries
            .entry(sink.java_reference_identity() as usize)
            .or_insert_with(|| {
                let delivered = JavaSyncStreamCounter::new(0);
                (
                    sink.clone(),
                    make(delivered.clone(), sink.clone()),
                    delivered,
                )
            });
        (entry.1.clone(), entry.2.clone())
    }
}
impl<I, O> Clone for JavaSyncStreamSinkCache<I, O> {
    fn clone(&self) -> Self {
        Self {
            entries: self.entries.clone(),
        }
    }
}

struct JavaLocalStreamOperations<T> {
    exact_size: Box<dyn std::ops::Fn() -> Result<Option<i64>, JavaException> + 'static>,
    prepare: Box<dyn std::ops::Fn() -> Result<(), JavaException> + 'static>,
    advance: Box<dyn std::ops::Fn(JavaLocalStreamSink<T>) -> Result<bool, JavaException> + 'static>,
    bulk: Box<dyn std::ops::Fn(JavaLocalStreamSink<T>) -> Result<(), JavaException> + 'static>,
}
/// A traversal capability, not the Java Stream consumption/link cell.
/// All callbacks are owned; operations retain no runtime state guard
/// while calling a source operation, mapping function or terminal sink.
pub struct JavaLocalStreamTraversal<T> {
    operations: std::rc::Rc<JavaLocalStreamOperations<T>>,
    characteristics: i32,
    source_head: bool,
}
impl<T> Clone for JavaLocalStreamTraversal<T> {
    fn clone(&self) -> Self {
        Self {
            operations: self.operations.clone(),
            characteristics: self.characteristics,
            source_head: self.source_head,
        }
    }
}
impl<T: 'static> JavaLocalStreamTraversal<T> {
    /// Explicit adapter witness: the caller supplies the exact source
    /// operations. It does not certify arbitrary native Item/Action ABI.
    pub fn from_operations<E, A, B>(
        characteristics: i32,
        exact_size: E,
        advance: A,
        bulk: B,
    ) -> Self
    where
        E: std::ops::Fn() -> Result<Option<i64>, JavaException> + 'static,
        A: std::ops::Fn(JavaLocalStreamSink<T>) -> Result<bool, JavaException> + 'static,
        B: std::ops::Fn(JavaLocalStreamSink<T>) -> Result<(), JavaException> + 'static,
    {
        let exact_size = <std::rc::Rc<_>>::new(exact_size);
        let query = exact_size.clone();
        let mut source = Self::stage_operations(
            characteristics,
            move || query(),
            move || exact_size().map(|_| ()),
            advance,
            bulk,
        );
        source.source_head = true;
        source
    }
    fn stage_operations<E, P, A, B>(
        characteristics: i32,
        exact_size: E,
        prepare: P,
        advance: A,
        bulk: B,
    ) -> Self
    where
        E: std::ops::Fn() -> Result<Option<i64>, JavaException> + 'static,
        P: std::ops::Fn() -> Result<(), JavaException> + 'static,
        A: std::ops::Fn(JavaLocalStreamSink<T>) -> Result<bool, JavaException> + 'static,
        B: std::ops::Fn(JavaLocalStreamSink<T>) -> Result<(), JavaException> + 'static,
    {
        Self {
            operations: <std::rc::Rc<_>>::new(JavaLocalStreamOperations {
                exact_size: Box::new(exact_size),
                prepare: Box::new(prepare),
                advance: Box::new(advance),
                bulk: Box::new(bulk),
            }),
            characteristics,
            source_head: false,
        }
    }
    pub fn for_each_owned_result(&self, sink: JavaLocalStreamSink<T>) -> Result<(), JavaException> {
        if !self.source_head {
            self.prepare_terminal()?;
        }
        self.bulk_unprepared(sink)
    }
    /// Return exactly the caller's canonical allocation. The sink can
    /// outlive this terminal and mutate that same allocation afterward.
    /// No T:Clone, payload snapshot, borrowed capture or new owner.
    pub fn collect_owned_result<A, M>(
        &self,
        accumulator: A,
        make_sink: M,
    ) -> Result<A, JavaException>
    where
        M: std::ops::FnOnce(&A) -> JavaLocalStreamSink<T>,
    {
        let sink = make_sink(&accumulator);
        self.prepare_terminal()?;
        self.bulk_unprepared(sink)?;
        Ok(accumulator)
    }
    pub fn map_owned<U: 'static, F>(&self, mapper: F) -> JavaLocalStreamTraversal<U>
    where
        F: std::ops::Fn(T) -> Result<U, JavaException> + 'static,
    {
        let mapper = <std::rc::Rc<_>>::new(mapper);
        let cache = JavaLocalStreamSinkCache::<T, U>::new();
        let advance_cache = cache.clone();
        let prepare_parent = self.clone();
        let exact_parent = self.clone();
        let advance_parent = self.clone();
        let bulk_parent = self.clone();
        let advance_map = mapper.clone();
        JavaLocalStreamTraversal::stage_operations(
            self.characteristics & !(0x0001 | 0x0004),
            move || exact_parent.exact_size_if_known_result(),
            move || prepare_parent.prepare_terminal(),
            move |sink| {
                let mapper = advance_map.clone();
                let (wrapper, _) = advance_cache.wrapper(&sink, move |_, sink| {
                    JavaLocalStreamSink::new(move |value| sink.accept_result(mapper(value)?))
                });
                advance_parent.try_advance_owned_result(wrapper)
            },
            move |sink| {
                let mapper = mapper.clone();
                let (wrapper, _) = cache.wrapper(&sink, move |_, sink| {
                    JavaLocalStreamSink::new(move |value| sink.accept_result(mapper(value)?))
                });
                bulk_parent.bulk_unprepared(wrapper)
            },
        )
    }
    pub fn filter_owned<F>(&self, predicate: F) -> Self
    where
        F: std::ops::Fn(&T) -> Result<bool, JavaException> + 'static,
    {
        let predicate = <std::rc::Rc<_>>::new(predicate);
        let cache = JavaLocalStreamSinkCache::<T, T>::new();
        let advance_cache = cache.clone();
        let prepare_parent = self.clone();
        let advance_parent = self.clone();
        let bulk_parent = self.clone();
        let advance_predicate = predicate.clone();
        Self::stage_operations(
            self.characteristics & !(0x0040 | 0x4000),
            || Ok(None),
            move || prepare_parent.prepare_terminal(),
            move |sink| {
                let predicate = advance_predicate.clone();
                let (checked, delivered) = advance_cache.wrapper(&sink, move |delivered, sink| {
                    JavaLocalStreamSink::new(move |value| {
                        if predicate(&value)? {
                            delivered.increment();
                            sink.accept_result(value)?;
                        }
                        Ok(())
                    })
                });
                let before = delivered.get();
                while advance_parent.try_advance_owned_result(checked.clone())? {
                    if delivered.get() != before {
                        return Ok(true);
                    }
                }
                Ok(false)
            },
            move |sink| {
                let predicate = predicate.clone();
                let (checked, _) = cache.wrapper(&sink, move |delivered, sink| {
                    JavaLocalStreamSink::new(move |value| {
                        if predicate(&value)? {
                            delivered.increment();
                            sink.accept_result(value)?;
                        }
                        Ok(())
                    })
                });
                bulk_parent.bulk_unprepared(checked)
            },
        )
    }
    /// One set belongs to the complete sequential pipeline, not to a sink or
    /// cursor call. The set loan ends before forwarding an element downstream.
    fn distinct_integral_owned(&self) -> Self
    where T: Copy + Eq + std::hash::Hash {
        let seen = std::cell::RefCell::new(std::collections::HashSet::<T>::new());
        let mut stage = self.filter_owned(move |value| Ok(seen.borrow_mut().insert(*value)));
        // filter_owned removes SIZED and SUBSIZED. A downstream count must
        // traverse rather than reuse the source's original exact size.
        stage.characteristics |= 0x0001;
        stage
    }
    pub fn limit_owned_result(&self, maximum: i64) -> Result<Self, JavaException> {
        if maximum < 0 {
            return Err(JavaException::new(
                "IllegalArgumentException",
                maximum.to_string(),
            ));
        }
        let remaining = JavaLocalStreamCounter::new(maximum);
        let size_remaining = remaining.clone();
        let advance_remaining = remaining.clone();
        let bulk_remaining = remaining;
        let cache = JavaLocalStreamSinkCache::<T, T>::new();
        let advance_cache = cache.clone();
        let prepare_parent = self.clone();
        let exact_parent = self.clone();
        let advance_parent = self.clone();
        let bulk_parent = self.clone();
        Ok(Self::stage_operations(
            self.characteristics,
            move || {
                exact_parent
                    .exact_size_if_known_result()
                    .map(|size| size.map(|size| size.min(size_remaining.get())))
            },
            move || prepare_parent.prepare_terminal(),
            move |sink| {
                if advance_remaining.get() == 0 {
                    return Ok(false);
                }
                let remaining = advance_remaining.clone();
                let (wrapped, _) = advance_cache.wrapper(&sink, move |_, sink| {
                    JavaLocalStreamSink::new(move |value| {
                        if remaining.take_one() {
                            sink.accept_result(value)?;
                        }
                        Ok(())
                    })
                });
                advance_parent.try_advance_owned_result(wrapped)
            },
            move |sink| {
                let remaining = bulk_remaining.clone();
                let (wrapped, _) = cache.wrapper(&sink, move |_, sink| {
                    JavaLocalStreamSink::new(move |value| {
                        if remaining.take_one() {
                            sink.accept_result(value)?;
                        }
                        Ok(())
                    })
                });
                while bulk_remaining.get() > 0 {
                    if !bulk_parent.try_advance_owned_result(wrapped.clone())? {
                        break;
                    }
                }
                Ok(())
            },
        ))
    }
    pub fn any_match_owned_result<F>(&self, predicate: F) -> Result<bool, JavaException>
    where
        F: std::ops::Fn(T) -> Result<bool, JavaException> + 'static,
    {
        self.prepare_terminal()?;
        let found = JavaLocalStreamCounter::new(0);
        let output = found.clone();
        let sink = JavaLocalStreamSink::new(move |value| {
            if predicate(value)? {
                output.set(1);
            }
            Ok(())
        });
        while self.try_advance_owned_result(sink.clone())? {
            if found.get() != 0 {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

struct JavaSyncStreamOperations<T> {
    exact_size: Box<dyn std::ops::Fn() -> Result<Option<i64>, JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static>,
    prepare: Box<dyn std::ops::Fn() -> Result<(), JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static>,
    advance:
        Box<dyn std::ops::Fn(JavaSyncStreamSink<T>) -> Result<bool, JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static>,
    bulk: Box<dyn std::ops::Fn(JavaSyncStreamSink<T>) -> Result<(), JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static>,
}
/// A traversal capability, not the Java Stream consumption/link cell.
/// All callbacks are owned; operations retain no runtime state guard
/// while calling a source operation, mapping function or terminal sink.
pub struct JavaSyncStreamTraversal<T> {
    operations: std::sync::Arc<JavaSyncStreamOperations<T>>,
    characteristics: i32,
    source_head: bool,
}
impl<T> Clone for JavaSyncStreamTraversal<T> {
    fn clone(&self) -> Self {
        Self {
            operations: self.operations.clone(),
            characteristics: self.characteristics,
            source_head: self.source_head,
        }
    }
}
impl<T: 'static> JavaSyncStreamTraversal<T> {
    /// Explicit adapter witness: the caller supplies the exact source
    /// operations. It does not certify arbitrary native Item/Action ABI.
    pub fn from_operations<E, A, B>(
        characteristics: i32,
        exact_size: E,
        advance: A,
        bulk: B,
    ) -> Self
    where
        E: std::ops::Fn() -> Result<Option<i64>, JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
        A: std::ops::Fn(JavaSyncStreamSink<T>) -> Result<bool, JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
        B: std::ops::Fn(JavaSyncStreamSink<T>) -> Result<(), JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
    {
        let exact_size = <std::sync::Arc<_>>::new(exact_size);
        let query = exact_size.clone();
        let mut source = Self::stage_operations(
            characteristics,
            move || query(),
            move || exact_size().map(|_| ()),
            advance,
            bulk,
        );
        source.source_head = true;
        source
    }
    fn stage_operations<E, P, A, B>(
        characteristics: i32,
        exact_size: E,
        prepare: P,
        advance: A,
        bulk: B,
    ) -> Self
    where
        E: std::ops::Fn() -> Result<Option<i64>, JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
        P: std::ops::Fn() -> Result<(), JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
        A: std::ops::Fn(JavaSyncStreamSink<T>) -> Result<bool, JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
        B: std::ops::Fn(JavaSyncStreamSink<T>) -> Result<(), JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
    {
        Self {
            operations: <std::sync::Arc<_>>::new(JavaSyncStreamOperations {
                exact_size: Box::new(exact_size),
                prepare: Box::new(prepare),
                advance: Box::new(advance),
                bulk: Box::new(bulk),
            }),
            characteristics,
            source_head: false,
        }
    }
    fn prepare_terminal(&self) -> Result<(), JavaException> {
        (self.operations.prepare)()
    }
    fn bulk_unprepared(&self, sink: JavaSyncStreamSink<T>) -> Result<(), JavaException> {
        (self.operations.bulk)(sink)
    }
    pub fn characteristics(&self) -> i32 {
        self.characteristics
    }
    pub fn exact_size_if_known_result(&self) -> Result<Option<i64>, JavaException> {
        if self.characteristics & 0x0040 == 0 {
            return Ok(None);
        }
        (self.operations.exact_size)().map(|size| size.filter(|size| *size >= 0))
    }
    pub fn try_advance_owned_result(
        &self,
        sink: JavaSyncStreamSink<T>,
    ) -> Result<bool, JavaException> {
        (self.operations.advance)(sink)
    }
    pub fn for_each_owned_result(&self, sink: JavaSyncStreamSink<T>) -> Result<(), JavaException> {
        if !self.source_head {
            self.prepare_terminal()?;
        }
        self.bulk_unprepared(sink)
    }
    /// Return exactly the caller's canonical allocation. The sink can
    /// outlive this terminal and mutate that same allocation afterward.
    /// No T:Clone, payload snapshot, borrowed capture or new owner.
    pub fn collect_owned_result<A, M>(
        &self,
        accumulator: A,
        make_sink: M,
    ) -> Result<A, JavaException>
    where
        M: std::ops::FnOnce(&A) -> JavaSyncStreamSink<T>,
    {
        let sink = make_sink(&accumulator);
        self.prepare_terminal()?;
        self.bulk_unprepared(sink)?;
        Ok(accumulator)
    }
    pub fn count_owned_result(&self) -> Result<i64, JavaException> {
        if let Some(size) = self.exact_size_if_known_result()? {
            return Ok(size);
        }
        let count = JavaSyncStreamCounter::new(0);
        let output = count.clone();
        self.prepare_terminal()?;
        self.bulk_unprepared(JavaSyncStreamSink::new(move |_| {
            output.increment();
            Ok(())
        }))?;
        Ok(count.get())
    }
    pub fn map_owned<U: 'static, F>(&self, mapper: F) -> JavaSyncStreamTraversal<U>
    where
        F: std::ops::Fn(T) -> Result<U, JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
    {
        let mapper = <std::sync::Arc<_>>::new(mapper);
        let cache = JavaSyncStreamSinkCache::<T, U>::new();
        let advance_cache = cache.clone();
        let prepare_parent = self.clone();
        let exact_parent = self.clone();
        let advance_parent = self.clone();
        let bulk_parent = self.clone();
        let advance_map = mapper.clone();
        JavaSyncStreamTraversal::stage_operations(
            self.characteristics & !(0x0001 | 0x0004),
            move || exact_parent.exact_size_if_known_result(),
            move || prepare_parent.prepare_terminal(),
            move |sink| {
                let mapper = advance_map.clone();
                let (wrapper, _) = advance_cache.wrapper(&sink, move |_, sink| {
                    JavaSyncStreamSink::new(move |value| sink.accept_result(mapper(value)?))
                });
                advance_parent.try_advance_owned_result(wrapper)
            },
            move |sink| {
                let mapper = mapper.clone();
                let (wrapper, _) = cache.wrapper(&sink, move |_, sink| {
                    JavaSyncStreamSink::new(move |value| sink.accept_result(mapper(value)?))
                });
                bulk_parent.bulk_unprepared(wrapper)
            },
        )
    }
    pub fn filter_owned<F>(&self, predicate: F) -> Self
    where
        F: std::ops::Fn(&T) -> Result<bool, JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
    {
        let predicate = <std::sync::Arc<_>>::new(predicate);
        let cache = JavaSyncStreamSinkCache::<T, T>::new();
        let advance_cache = cache.clone();
        let prepare_parent = self.clone();
        let advance_parent = self.clone();
        let bulk_parent = self.clone();
        let advance_predicate = predicate.clone();
        Self::stage_operations(
            self.characteristics & !(0x0040 | 0x4000),
            || Ok(None),
            move || prepare_parent.prepare_terminal(),
            move |sink| {
                let predicate = advance_predicate.clone();
                let (checked, delivered) = advance_cache.wrapper(&sink, move |delivered, sink| {
                    JavaSyncStreamSink::new(move |value| {
                        if predicate(&value)? {
                            delivered.increment();
                            sink.accept_result(value)?;
                        }
                        Ok(())
                    })
                });
                let before = delivered.get();
                while advance_parent.try_advance_owned_result(checked.clone())? {
                    if delivered.get() != before {
                        return Ok(true);
                    }
                }
                Ok(false)
            },
            move |sink| {
                let predicate = predicate.clone();
                let (checked, _) = cache.wrapper(&sink, move |delivered, sink| {
                    JavaSyncStreamSink::new(move |value| {
                        if predicate(&value)? {
                            delivered.increment();
                            sink.accept_result(value)?;
                        }
                        Ok(())
                    })
                });
                bulk_parent.bulk_unprepared(checked)
            },
        )
    }
    pub fn limit_owned_result(&self, maximum: i64) -> Result<Self, JavaException> {
        if maximum < 0 {
            return Err(JavaException::new(
                "IllegalArgumentException",
                maximum.to_string(),
            ));
        }
        let remaining = JavaSyncStreamCounter::new(maximum);
        let size_remaining = remaining.clone();
        let advance_remaining = remaining.clone();
        let bulk_remaining = remaining;
        let cache = JavaSyncStreamSinkCache::<T, T>::new();
        let advance_cache = cache.clone();
        let prepare_parent = self.clone();
        let exact_parent = self.clone();
        let advance_parent = self.clone();
        let bulk_parent = self.clone();
        Ok(Self::stage_operations(
            self.characteristics,
            move || {
                exact_parent
                    .exact_size_if_known_result()
                    .map(|size| size.map(|size| size.min(size_remaining.get())))
            },
            move || prepare_parent.prepare_terminal(),
            move |sink| {
                if advance_remaining.get() == 0 {
                    return Ok(false);
                }
                let remaining = advance_remaining.clone();
                let (wrapped, _) = advance_cache.wrapper(&sink, move |_, sink| {
                    JavaSyncStreamSink::new(move |value| {
                        if remaining.take_one() {
                            sink.accept_result(value)?;
                        }
                        Ok(())
                    })
                });
                advance_parent.try_advance_owned_result(wrapped)
            },
            move |sink| {
                let remaining = bulk_remaining.clone();
                let (wrapped, _) = cache.wrapper(&sink, move |_, sink| {
                    JavaSyncStreamSink::new(move |value| {
                        if remaining.take_one() {
                            sink.accept_result(value)?;
                        }
                        Ok(())
                    })
                });
                while bulk_remaining.get() > 0 {
                    if !bulk_parent.try_advance_owned_result(wrapped.clone())? {
                        break;
                    }
                }
                Ok(())
            },
        ))
    }
    pub fn any_match_owned_result<F>(&self, predicate: F) -> Result<bool, JavaException>
    where
        F: std::ops::Fn(T) -> Result<bool, JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
    {
        self.prepare_terminal()?;
        let found = JavaSyncStreamCounter::new(0);
        let output = found.clone();
        let sink = JavaSyncStreamSink::new(move |value| {
            if predicate(value)? {
                output.set(1);
            }
            Ok(())
        });
        while self.try_advance_owned_result(sink.clone())? {
            if found.get() != 0 {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

impl<T> JavaLocalStreamTraversal<T> {
    fn prepare_terminal(&self) -> Result<(), JavaException> {
        (self.operations.prepare)()
    }
    fn bulk_unprepared(&self, sink: JavaLocalStreamSink<T>) -> Result<(), JavaException> {
        (self.operations.bulk)(sink)
    }
    pub fn characteristics(&self) -> i32 {
        self.characteristics
    }
    pub fn exact_size_if_known_result(&self) -> Result<Option<i64>, JavaException> {
        if self.characteristics & 0x0040 == 0 {
            return Ok(None);
        }
        (self.operations.exact_size)().map(|size| size.filter(|size| *size >= 0))
    }
    pub fn count_owned_result(&self) -> Result<i64, JavaException> {
        if let Some(size) = self.exact_size_if_known_result()? {
            return Ok(size);
        }
        let count = JavaLocalStreamCounter::new(0);
        let output = count.clone();
        self.prepare_terminal()?;
        self.bulk_unprepared(JavaLocalStreamSink::new(move |_| {
            output.increment();
            Ok(())
        }))?;
        Ok(count.get())
    }
    pub fn try_advance_owned_result(
        &self,
        sink: JavaLocalStreamSink<T>,
    ) -> Result<bool, JavaException> {
        (self.operations.advance)(sink)
    }
}

/// Owned FIFO adapter for the legacy Rust Iterator convenience boundary.
/// The internal sink is stable even when callers consume successive values.
pub struct JavaOwnedStreamIterator<T> {
    traversal: JavaLocalStreamTraversal<T>,
    buffer: std::rc::Rc<std::cell::RefCell<std::collections::VecDeque<T>>>,
    sink: JavaLocalStreamSink<T>,
    finished: bool,
}
impl<T: 'static> JavaOwnedStreamIterator<T> {
    pub fn new(traversal: JavaLocalStreamTraversal<T>) -> Self {
        let buffer = std::rc::Rc::new(std::cell::RefCell::new(std::collections::VecDeque::new()));
        let output = buffer.clone();
        let sink = JavaLocalStreamSink::new(move |value| {
            output.borrow_mut().push_back(value);
            Ok(())
        });
        Self {
            traversal,
            buffer,
            sink,
            finished: false,
        }
    }
}
impl<T> JavaOwnedStreamIterator<T> {
    pub fn into_traversal(self) -> JavaLocalStreamTraversal<T> {
        self.traversal
    }
}
impl<T> Iterator for JavaOwnedStreamIterator<T> {
    type Item = Result<T, JavaException>;
    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        loop {
            if let Some(value) = self.buffer.borrow_mut().pop_front() {
                return Some(Ok(value));
            }
            match self.traversal.try_advance_owned_result(self.sink.clone()) {
                Ok(true) => {}
                Ok(false) => {
                    self.finished = true;
                    return None;
                }
                Err(error) => {
                    self.finished = true;
                    return Some(Err(error));
                }
            }
        }
    }
}

// Compatibility only: opaque Rust Iterator/FnMut factories are not native Java
// source protocol proofs. Move their state out before invoking any user code.
enum JavaOwnedLegacyIteratorState<T> {
    Pending(
        Option<
            Box<
                dyn std::ops::FnOnce() -> Result<
                    Box<dyn Iterator<Item = Result<T, JavaException>>>,
                    JavaException,
                >,
            >,
        >,
    ),
    Ready(Box<dyn Iterator<Item = Result<T, JavaException>>>),
    Active,
    Finished,
}
fn java_owned_legacy_iterator_next<T>(
    state: &std::rc::Rc<std::cell::RefCell<JavaOwnedLegacyIteratorState<T>>>,
) -> Option<Result<T, JavaException>> {
    let current = std::mem::replace(
        &mut *state.borrow_mut(),
        JavaOwnedLegacyIteratorState::Active,
    );
    let mut iterator = match current {
        JavaOwnedLegacyIteratorState::Pending(mut factory) => {
            match factory.take().expect("pending Rust iterator factory")() {
                Ok(iterator) => iterator,
                Err(error) => {
                    *state.borrow_mut() = JavaOwnedLegacyIteratorState::Finished;
                    return Some(Err(error));
                }
            }
        }
        JavaOwnedLegacyIteratorState::Ready(iterator) => iterator,
        JavaOwnedLegacyIteratorState::Finished => {
            *state.borrow_mut() = JavaOwnedLegacyIteratorState::Finished;
            return None;
        }
        JavaOwnedLegacyIteratorState::Active => {
            return Some(Err(JavaException::new(
                "IllegalStateException",
                "reentrant legacy Rust iterator".to_string(),
            )));
        }
    };
    let value = iterator.next();
    *state.borrow_mut() = if value.is_none() {
        JavaOwnedLegacyIteratorState::Finished
    } else {
        JavaOwnedLegacyIteratorState::Ready(iterator)
    };
    value
}
pub fn java_owned_traversal_from_legacy_factory<T: 'static, F, I>(
    factory: F,
) -> JavaLocalStreamTraversal<T>
where
    F: std::ops::FnOnce() -> Result<I, JavaException> + 'static,
    I: Iterator<Item = Result<T, JavaException>> + 'static,
{
    let state = std::rc::Rc::new(std::cell::RefCell::new(
        JavaOwnedLegacyIteratorState::Pending(Some(Box::new(move || {
            factory().map(|it| Box::new(it) as Box<dyn Iterator<Item = Result<T, JavaException>>>)
        }))),
    ));
    let advance = state.clone();
    let bulk = state;
    JavaLocalStreamTraversal::from_operations(
        0,
        || Ok(None),
        move |sink| match java_owned_legacy_iterator_next(&advance) {
            Some(Ok(value)) => {
                sink.accept_result(value)?;
                Ok(true)
            }
            Some(Err(error)) => Err(error),
            None => Ok(false),
        },
        move |sink| {
            while let Some(value) = java_owned_legacy_iterator_next(&bulk) {
                sink.accept_result(value?)?;
            }
            Ok(())
        },
    )
}
