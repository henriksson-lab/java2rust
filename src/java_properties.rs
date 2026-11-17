/// A compiler-selected key operation pair over the SAME original Object header.
/// Option<Self> at a Java call boundary denotes Java null, never missing proof.
pub struct JavaPropertiesObjectKey<O> {
    original: O,
    hash: JavaObjectHashQuery,
    equals: JavaObjectEqualsQuery,
}
impl<O> JavaPropertiesObjectKey<O> {
    pub fn from_original_operations(original: O, hash: JavaObjectHashQuery, equals: JavaObjectEqualsQuery) -> Self {
        Self { original, hash, equals }
    }
}
trait JavaPropertiesStoredObject: Clone {
    fn local_header(&self) -> JavaErasedValue;
    fn from_string_header(value: JavaString) -> Self;
}
impl JavaPropertiesStoredObject for JavaErasedValue {
    fn local_header(&self) -> JavaErasedValue { self.clone() }
    fn from_string_header(value: JavaString) -> Self { Self::from_java_string_with_object_equals(value) }
}
impl JavaPropertiesStoredObject for JavaSyncErasedReference {
    fn local_header(&self) -> JavaErasedValue { self.local_view() }
    fn from_string_header(value: JavaString) -> Self { Self::from_java_string_with_object_equals(value) }
}
impl<O: JavaPropertiesStoredObject> JavaPropertiesObjectKey<O> {
    pub fn try_from_original_header(original: O) -> Option<Self> {
        let header = original.local_header();
        let hash = JavaObjectHashQuery::try_from_erased(Some(&header))?;
        let equals = JavaObjectEqualsQuery::try_from_erased(Some(&header))?;
        Some(Self::from_original_operations(original, hash, equals))
    }
    pub fn from_native_string(original: JavaString) -> Self {
        let hash_original = original.clone();
        let equals_original = original.clone();
        let hash = JavaObjectHashQuery::from_original_operation(Box::new(
            JavaCanonicalObjectHashOperation::from_fn(move || JavaHashCode::java_hash_code_result(&hash_original)),
        ));
        let equals = JavaObjectEqualsQuery::from_original_operation(Box::new(
            JavaCanonicalObjectEqualsOperation::from_fn(move |other: Option<&JavaErasedValue>|
                java_erased_any_equals_result(&equals_original, other.map(|header| header as &dyn std::any::Any))),
        ));
        Self::from_original_operations(O::from_string_header(original), hash, equals)
    }
}

struct JavaPropertiesEntry<O> { id: u64, hash: i32, key: O, value: O }
struct JavaPropertiesState<O, D> {
    entries: Vec<JavaPropertiesEntry<O>>,
    defaults: Option<D>,
    version: u64,
    next_id: u64,
}
impl<O, D> JavaPropertiesState<O, D> {
    fn new(defaults: Option<D>) -> Self { Self { entries: Vec::new(), defaults, version: 0, next_id: 0 } }
}
struct JavaLocalPropertiesCore {
    monitor: JavaMonitor,
    state: std::cell::RefCell<JavaPropertiesState<JavaErasedValue, JavaPropertiesReadView>>,
}
struct JavaSyncPropertiesCore {
    monitor: JavaMonitor,
    state: std::sync::Mutex<JavaPropertiesState<JavaSyncErasedReference, JavaSyncProperties>>,
}

#[derive(Clone)]
pub struct JavaSyncProperties { core: std::sync::Arc<JavaSyncPropertiesCore> }
#[derive(Clone)]
enum JavaPropertiesReadOriginal { Local(JavaProperties), Synchronized(JavaSyncProperties) }
#[derive(Clone)]
pub struct JavaProperties { core: std::rc::Rc<JavaLocalPropertiesCore> }
#[derive(Clone)]
pub struct JavaPropertiesReadView { original: JavaPropertiesReadOriginal }

trait JavaPropertiesStorage {
    type Object: JavaPropertiesStoredObject;
    type Defaults: Clone;
    fn read<R>(&self, read: impl FnOnce(&JavaPropertiesState<Self::Object, Self::Defaults>) -> R) -> R;
    fn write<R>(&self, write: impl FnOnce(&mut JavaPropertiesState<Self::Object, Self::Defaults>) -> R) -> R;
    fn monitor(&self) -> &JavaMonitor;
}
impl JavaPropertiesStorage for JavaProperties {
    type Object = JavaErasedValue;
    type Defaults = JavaPropertiesReadView;
    fn read<R>(&self, read: impl FnOnce(&JavaPropertiesState<Self::Object, Self::Defaults>) -> R) -> R { read(&self.core.state.borrow()) }
    fn write<R>(&self, write: impl FnOnce(&mut JavaPropertiesState<Self::Object, Self::Defaults>) -> R) -> R { write(&mut self.core.state.borrow_mut()) }
    fn monitor(&self) -> &JavaMonitor { &self.core.monitor }
}
impl JavaPropertiesStorage for JavaSyncProperties {
    type Object = JavaSyncErasedReference;
    type Defaults = JavaSyncProperties;
    fn read<R>(&self, read: impl FnOnce(&JavaPropertiesState<Self::Object, Self::Defaults>) -> R) -> R {
        read(&self.core.state.lock().unwrap_or_else(|poison| poison.into_inner()))
    }
    fn write<R>(&self, write: impl FnOnce(&mut JavaPropertiesState<Self::Object, Self::Defaults>) -> R) -> R {
        write(&mut self.core.state.lock().unwrap_or_else(|poison| poison.into_inner()))
    }
    fn monitor(&self) -> &JavaMonitor { &self.core.monitor }
}
fn java_properties_null() -> JavaException { JavaException::new("NullPointerException", "null Properties key or value".to_string()) }
fn java_properties_string(header: &JavaErasedValue) -> Option<JavaString> {
    // A native String test, never Object.toString or a throwing String cast.
    header.as_any().downcast_ref::<JavaString>().cloned()
}

/// Returns an entry identity plus the snapshot version. No payload guard spans
/// hash/equals callbacks. Hash is calculated once by the caller, not on retries.
fn java_properties_find<S: JavaPropertiesStorage, O: JavaPropertiesStoredObject>(store: &S, key: &JavaPropertiesObjectKey<O>, hash: i32)
    -> Result<(Option<u64>, u64), JavaException>
{
    loop {
        let (candidates, version) = store.read(|state| (
            state.entries.iter().filter(|entry| entry.hash == hash)
                .map(|entry| (entry.id, entry.key.clone())).collect::<Vec<_>>(), state.version,
        ));
        let query = key.original.local_header();
        let mut found = None;
        for (id, candidate) in candidates {
            let candidate = candidate.local_header();
            if query.java_reference_identity() == candidate.java_reference_identity()
                || key.equals.matches_result(Some(&candidate))?
            { found = Some(id); break; }
        }
        if store.read(|state| state.version == version) { return Ok((found, version)); }
        // Reentrant structural mutation has no accepted ordering contract here;
        // retry the original checked query without rehashing or using stale IDs.
    }
}
fn java_properties_get<S: JavaPropertiesStorage, O: JavaPropertiesStoredObject>(store: &S, key: Option<JavaPropertiesObjectKey<O>>)
    -> Result<Option<S::Object>, JavaException>
{
    let key = key.ok_or_else(java_properties_null)?;
    let hash = key.hash.hash_result()?;
    loop {
        let (id, version) = java_properties_find(store, &key, hash)?;
        let result = store.read(|state| (state.version == version).then(||
            id.and_then(|id| state.entries.iter().find(|entry| entry.id == id).map(|entry| entry.value.clone()))));
        if let Some(value) = result { return Ok(value); }
    }
}
fn java_properties_put<S: JavaPropertiesStorage>(store: &S, key: Option<JavaPropertiesObjectKey<S::Object>>, value: Option<S::Object>)
    -> Result<Option<S::Object>, JavaException>
{
    // Java caller has already evaluated BOTH arguments. No key callback before
    // rejecting null value, and no state mutation before a checked operation.
    let key = key.ok_or_else(java_properties_null)?;
    let value = value.ok_or_else(java_properties_null)?;
    let _monitor = store.monitor().enter();
    let hash = key.hash.hash_result()?;
    loop {
        let (id, version) = java_properties_find(store, &key, hash)?;
        let committed = store.write(|state| {
            if state.version != version { return None; }
            let previous = if let Some(id) = id {
                let entry = state.entries.iter_mut().find(|entry| entry.id == id)?;
                Some(std::mem::replace(&mut entry.value, value.clone()))
            } else {
                let id = state.next_id;
                state.next_id = state.next_id.wrapping_add(1);
                state.entries.push(JavaPropertiesEntry { id, hash, key: key.original.clone(), value: value.clone() });
                state.version = state.version.wrapping_add(1);
                None
            };
            Some(previous)
        });
        if let Some(previous) = committed { return Ok(previous); }
    }
}
fn java_properties_merge_names(names: &mut Vec<JavaErasedValue>, current: Vec<JavaErasedValue>) -> Result<(), JavaException> {
    for header in current {
        let string = java_properties_string(&header).ok_or_else(|| JavaException::new("ClassCastException", "Properties key is not a String".to_string()))?;
        if !names.iter().any(|existing| java_properties_string(existing)
            .is_some_and(|existing| JavaMapKey::java_map_key_eq(&string, &existing))) { names.push(header); }
    }
    Ok(())
}

impl JavaProperties {
    pub fn new_0() -> Self { Self::new_1(None) }
    pub fn new_1(defaults: Option<JavaPropertiesReadView>) -> Self {
        Self { core: std::rc::Rc::new(JavaLocalPropertiesCore {
            monitor: JavaMonitor::new(), state: std::cell::RefCell::new(JavaPropertiesState::new(defaults)),
        }) }
    }
    pub fn read_view(&self) -> JavaPropertiesReadView { JavaPropertiesReadView { original: JavaPropertiesReadOriginal::Local(self.clone()) } }
    pub fn get_1(&self, key: Option<JavaPropertiesObjectKey<JavaErasedValue>>) -> Result<Option<JavaErasedValue>, JavaException> { java_properties_get(self,key) }
    pub fn contains_key_1(&self,key:Option<JavaPropertiesObjectKey<JavaErasedValue>>)->Result<bool,JavaException>{Ok(self.get_1(key)?.is_some())}
    pub fn put_2(&self, key: Option<JavaPropertiesObjectKey<JavaErasedValue>>, value: Option<JavaErasedValue>) -> Result<Option<JavaErasedValue>, JavaException> { java_properties_put(self,key,value) }
    pub fn set_property_2(&self,key:Option<JavaString>,value:Option<JavaString>)->Result<Option<JavaErasedValue>,JavaException> {
        self.put_2(key.map(JavaPropertiesObjectKey::from_native_string),value.map(JavaErasedValue::from_java_string_with_object_equals))
    }
    pub fn get_property_1(&self,key:Option<JavaString>)->Result<Option<JavaString>,JavaException>{self.read_view().get_property_1(key)}
    pub fn get_property_2(&self,key:Option<JavaString>,fallback:Option<JavaString>)->Result<Option<JavaString>,JavaException>{self.read_view().get_property_2(key,fallback)}
    pub fn property_names_0(&self)->Result<Enumeration<JavaErasedValue>,JavaException>{self.read_view().property_names_0()}
    pub fn size_0(&self)->i32{self.read(|state|state.entries.len() as i32)}
    pub fn clear_0(&self){let _monitor=self.monitor().enter();self.write(|state|{state.entries.clear();state.version=state.version.wrapping_add(1);});}
}
impl JavaSyncProperties {
    pub fn new_0() -> Self { Self::new_1(None) }
    pub fn new_1(defaults: Option<Self>) -> Self { Self { core: std::sync::Arc::new(JavaSyncPropertiesCore { monitor: JavaMonitor::new(), state: std::sync::Mutex::new(JavaPropertiesState::new(defaults)) }) } }
    pub fn read_view(&self)->JavaPropertiesReadView{JavaPropertiesReadView{original:JavaPropertiesReadOriginal::Synchronized(self.clone())}}
    pub fn get_1<O: JavaPropertiesStoredObject>(&self,key:Option<JavaPropertiesObjectKey<O>>)->Result<Option<JavaSyncErasedReference>,JavaException>{java_properties_get(self,key)}
    pub fn contains_key_1<O:JavaPropertiesStoredObject>(&self,key:Option<JavaPropertiesObjectKey<O>>)->Result<bool,JavaException>{Ok(self.get_1(key)?.is_some())}
    pub fn put_2(&self,key:Option<JavaPropertiesObjectKey<JavaSyncErasedReference>>,value:Option<JavaSyncErasedReference>)->Result<Option<JavaSyncErasedReference>,JavaException>{java_properties_put(self,key,value)}
    pub fn set_property_2(&self,key:Option<JavaString>,value:Option<JavaString>)->Result<Option<JavaSyncErasedReference>,JavaException>{self.put_2(key.map(JavaPropertiesObjectKey::from_native_string),value.map(JavaSyncErasedReference::from_java_string_with_object_equals))}
    pub fn get_property_1(&self,key:Option<JavaString>)->Result<Option<JavaString>,JavaException>{self.read_view().get_property_1(key)}
    pub fn get_property_2(&self,key:Option<JavaString>,fallback:Option<JavaString>)->Result<Option<JavaString>,JavaException>{self.read_view().get_property_2(key,fallback)}
    pub fn property_names_0(&self)->Result<Enumeration<JavaErasedValue>,JavaException>{self.read_view().property_names_0()}
    pub fn size_0(&self)->i32{self.read(|state|state.entries.len() as i32)}
    pub fn clear_0(&self){let _monitor=self.monitor().enter();self.write(|state|{state.entries.clear();state.version=state.version.wrapping_add(1);});}
}
/// A read operation view retains the real local or synchronized original. It
/// is NOT a full local Properties mutator carrier or a transferable iterator.
impl JavaPropertiesReadView {
    pub fn get_1(&self,key:Option<JavaPropertiesObjectKey<JavaErasedValue>>)->Result<Option<JavaErasedValue>,JavaException>{
        match &self.original {
            JavaPropertiesReadOriginal::Local(store)=>store.get_1(key),
            JavaPropertiesReadOriginal::Synchronized(store)=>java_properties_get(store,key).map(|value|value.map(|header|header.local_view())),
        }
    }
    pub fn contains_key_1(&self,key:Option<JavaPropertiesObjectKey<JavaErasedValue>>)->Result<bool,JavaException>{Ok(self.get_1(key)?.is_some())}
    fn defaults_and_keys(&self)->(Option<Self>,Vec<JavaErasedValue>){
        match &self.original {
            JavaPropertiesReadOriginal::Local(store)=>store.read(|state|(state.defaults.clone(),state.entries.iter().map(|entry|entry.key.clone()).collect())),
            JavaPropertiesReadOriginal::Synchronized(store)=>store.read(|state|(state.defaults.as_ref().map(JavaSyncProperties::read_view),state.entries.iter().map(|entry|entry.key.local_view()).collect())),
        }
    }
    pub fn get_property_1(&self,key:Option<JavaString>)->Result<Option<JavaString>,JavaException>{
        let key=key.ok_or_else(java_properties_null)?;
        let value=self.get_1(Some(JavaPropertiesObjectKey::from_native_string(key.clone())))?;
        if let Some(string)=value.as_ref().and_then(java_properties_string){return Ok(Some(string));}
        let defaults=match &self.original {
            JavaPropertiesReadOriginal::Local(store)=>store.read(|state|state.defaults.clone()),
            JavaPropertiesReadOriginal::Synchronized(store)=>store.read(|state|state.defaults.as_ref().map(JavaSyncProperties::read_view)),
        };
        match defaults {Some(defaults)=>defaults.get_property_1(Some(key)),None=>Ok(None)}
    }
    pub fn get_property_2(&self,key:Option<JavaString>,fallback:Option<JavaString>)->Result<Option<JavaString>,JavaException>{Ok(self.get_property_1(key)?.or(fallback))}
    fn snapshot_names(&self)->Result<Vec<JavaErasedValue>,JavaException>{
        let (defaults,current)=self.defaults_and_keys();
        let mut names=match defaults{Some(defaults)=>defaults.snapshot_names()?,None=>Vec::new()};
        java_properties_merge_names(&mut names,current)?;Ok(names)
    }
    pub fn property_names_0(&self)->Result<Enumeration<JavaErasedValue>,JavaException>{Ok(Enumeration::from_iterator(JavaIterator::new(self.snapshot_names()?)))}
    pub fn size_0(&self)->i32{match &self.original{JavaPropertiesReadOriginal::Local(store)=>store.size_0(),JavaPropertiesReadOriginal::Synchronized(store)=>store.size_0()}}
}
impl Default for JavaProperties{fn default()->Self{Self::new_0()}}
impl Default for JavaSyncProperties{fn default()->Self{Self::new_0()}}
impl JavaReferenceIdentity for JavaProperties{fn java_reference_identity(&self)->*const(){std::rc::Rc::as_ptr(&self.core).cast()}}
impl JavaReferenceIdentity for JavaSyncProperties{fn java_reference_identity(&self)->*const(){std::sync::Arc::as_ptr(&self.core).cast()}}
impl JavaReferenceIdentity for JavaPropertiesReadView{fn java_reference_identity(&self)->*const(){match &self.original{JavaPropertiesReadOriginal::Local(store)=>store.java_reference_identity(),JavaPropertiesReadOriginal::Synchronized(store)=>store.java_reference_identity()}}}
impl std::fmt::Debug for JavaProperties {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.debug_struct("JavaProperties").field("identity",&(self.java_reference_identity() as usize)).finish()}
}
impl std::fmt::Debug for JavaSyncProperties {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.debug_struct("JavaSyncProperties").field("identity",&(self.java_reference_identity() as usize)).finish()}
}
impl std::fmt::Debug for JavaPropertiesReadView {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.debug_struct("JavaPropertiesReadView").field("identity",&(self.java_reference_identity() as usize)).finish()}
}
