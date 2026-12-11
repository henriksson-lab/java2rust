/// A typed reference whose original header can supply checked Java HashMap
/// operations. Comparability is a property of the two runtime classes, not
/// the Rust representation or the static bound on a Java type parameter.
pub trait JavaCheckedHashMapKey: JavaListQueryReference {
    fn java_map_comparable_result(&self, other: &Self) -> Result<Option<i32>, JavaException>;
}

impl<T: JavaCheckedHashMapKey> JavaCheckedHashMapKey for Option<T> {
    fn java_map_comparable_result(&self, other: &Self) -> Result<Option<i32>, JavaException> {
        match (self, other) {
            (Some(left), Some(right)) => left.java_map_comparable_result(right),
            _ => Ok(None),
        }
    }
}

impl JavaCheckedHashMapKey for JavaString {
    fn java_map_comparable_result(&self, other: &Self) -> Result<Option<i32>, JavaException> {
        Ok(Some(self.java_compare(other)))
    }
}

macro_rules! java_checked_map_boxed_number_key {
    ($boxed:ty, $primitive:ty, $compare:expr) => {
        impl JavaCheckedHashMapKey for $boxed {
            fn java_map_comparable_result(&self, other: &Self) -> Result<Option<i32>, JavaException> {
                let compare: fn($primitive, $primitive) -> i32 = $compare;
                Ok(Some(compare(self.primitive_value(), other.primitive_value())))
            }
        }
    };
}

java_checked_map_boxed_number_key!(JavaBoxedByte, i8, |left, right| i32::from(left) - i32::from(right));
java_checked_map_boxed_number_key!(JavaBoxedShort, i16, |left, right| i32::from(left) - i32::from(right));
java_checked_map_boxed_number_key!(JavaBoxedInteger, i32, |left, right| left.cmp(&right) as i32);
java_checked_map_boxed_number_key!(JavaBoxedLong, i64, |left, right| left.cmp(&right) as i32);
java_checked_map_boxed_number_key!(JavaBoxedFloat, f32, |left, right| left.java_tree_cmp(&right) as i32);
java_checked_map_boxed_number_key!(JavaBoxedDouble, f64, |left, right| left.java_tree_cmp(&right) as i32);

type JavaCheckedMapLink = Option<usize>;
const JAVA_CHECKED_MAP_DEFAULT_CAPACITY: usize = 16;
const JAVA_CHECKED_MAP_MAX_CAPACITY: usize = 1 << 30;

#[derive(Clone, Copy, Default)]
struct JavaCheckedMapTreeLinks {
    parent: JavaCheckedMapLink,
    left: JavaCheckedMapLink,
    right: JavaCheckedMapLink,
    red: bool,
}

#[derive(Default)]
struct JavaCheckedMapTree {
    root: JavaCheckedMapLink,
    nodes: std::collections::HashMap<usize, JavaCheckedMapTreeLinks>,
}

impl JavaCheckedMapTree {
    fn links(&self, node: usize) -> JavaCheckedMapTreeLinks {
        self.nodes[&node]
    }

    fn edit(&mut self, node: usize) -> &mut JavaCheckedMapTreeLinks {
        self.nodes
            .get_mut(&node)
            .expect("live checked HashMap tree entry")
    }

    fn child(&self, node: usize, left: bool) -> JavaCheckedMapLink {
        let links = self.links(node);
        if left { links.left } else { links.right }
    }

    fn set_child(&mut self, node: usize, left: bool, child: JavaCheckedMapLink) {
        let links = self.edit(node);
        if left {
            links.left = child;
        } else {
            links.right = child;
        }
    }

    fn is_red(&self, node: JavaCheckedMapLink) -> bool {
        node.is_some_and(|node| self.links(node).red)
    }

    fn rotate(&mut self, pivot: usize, left: bool) {
        let child = self
            .child(pivot, !left)
            .expect("checked HashMap rotation child");
        let moved = self.child(child, left);
        let parent = self.links(pivot).parent;
        self.set_child(pivot, !left, moved);
        self.set_child(child, left, Some(pivot));
        if let Some(moved) = moved {
            self.edit(moved).parent = Some(pivot);
        }
        self.edit(pivot).parent = Some(child);
        self.edit(child).parent = parent;
        if let Some(parent) = parent {
            let from_left = self.child(parent, true) == Some(pivot);
            self.set_child(parent, from_left, Some(child));
        } else {
            self.root = Some(child);
        }
    }

    fn insert(&mut self, added: usize, parent: JavaCheckedMapLink, left: bool) {
        self.nodes.insert(
            added,
            JavaCheckedMapTreeLinks {
                parent,
                red: parent.is_some(),
                ..Default::default()
            },
        );
        let Some(parent) = parent else {
            self.root = Some(added);
            return;
        };
        self.set_child(parent, left, Some(added));

        let mut node = added;
        while let Some(parent) = self
            .links(node)
            .parent
            .filter(|parent| self.links(*parent).red)
        {
            let grand = self
                .links(parent)
                .parent
                .expect("red checked HashMap parent has a grandparent");
            let parent_left = self.child(grand, true) == Some(parent);
            let uncle = self.child(grand, !parent_left);
            if let Some(uncle) = uncle.filter(|uncle| self.is_red(Some(*uncle))) {
                self.edit(parent).red = false;
                self.edit(uncle).red = false;
                self.edit(grand).red = true;
                node = grand;
                continue;
            }

            let promoted = if (self.child(parent, true) == Some(node)) == parent_left {
                parent
            } else {
                self.rotate(parent, parent_left);
                node
            };
            self.edit(promoted).red = false;
            self.edit(grand).red = true;
            self.rotate(grand, !parent_left);
            break;
        }
        self.edit(self.root.expect("checked HashMap tree root")).red = false;
    }

    fn transplant(&mut self, from: usize, to: JavaCheckedMapLink) {
        let parent = self.links(from).parent;
        if let Some(parent) = parent {
            let left = self.child(parent, true) == Some(from);
            self.set_child(parent, left, to);
        } else {
            self.root = to;
        }
        if let Some(to) = to {
            self.edit(to).parent = parent;
        }
    }

    fn remove_node(&mut self, removed: usize) {
        let old = self.links(removed);
        let sibling_direction = old.parent.map(|parent| self.child(parent, true) == Some(removed));
        let (replacement, parent, left, changed_red) = match (old.left, old.right) {
            (Some(left), Some(right)) => {
                let mut successor = right;
                while let Some(next) = self.child(successor, true) {
                    successor = next;
                }
                let successor_links = self.links(successor);
                let replacement = successor_links.right;
                let (parent, left_hole) = if successor == right {
                    (Some(successor), false)
                } else {
                    self.transplant(successor, replacement);
                    self.edit(successor).right = Some(right);
                    self.edit(right).parent = Some(successor);
                    (successor_links.parent, true)
                };
                self.transplant(removed, Some(successor));
                self.edit(successor).left = Some(left);
                self.edit(left).parent = Some(successor);
                self.edit(successor).red = old.red;
                (replacement, parent, left_hole, successor_links.red)
            }
            (left, right) => {
                let replacement = left.or(right);
                self.transplant(removed, replacement);
                (replacement, old.parent, sibling_direction.unwrap_or(false), old.red)
            }
        };
        self.nodes.remove(&removed);
        if !changed_red {
            self.repair_removed_black(replacement, parent, left);
        }
    }

    fn repair_removed_black(&mut self, mut node: JavaCheckedMapLink, mut parent: JavaCheckedMapLink, mut left: bool) {
        while node != self.root && !self.is_red(node) {
            let pivot = parent.expect("non-root black deficit has a parent");
            let mut sibling = self.child(pivot, !left).expect("black deficit has a sibling");
            if self.is_red(Some(sibling)) {
                self.edit(sibling).red = false;
                self.edit(pivot).red = true;
                self.rotate(pivot, left);
                sibling = self.child(pivot, !left).expect("rotated deficit has a sibling");
            }
            let near = self.child(sibling, left);
            let far = self.child(sibling, !left);
            if !self.is_red(near) && !self.is_red(far) {
                self.edit(sibling).red = true;
                node = Some(pivot);
                parent = self.links(pivot).parent;
                left = parent.is_some_and(|parent| self.child(parent, true) == node);
                continue;
            }
            if !self.is_red(far) {
                self.edit(near.expect("red child next to the deficit")).red = false;
                self.edit(sibling).red = true;
                self.rotate(sibling, !left);
                sibling = self.child(pivot, !left).expect("promotion produced a sibling");
            }
            self.edit(sibling).red = self.links(pivot).red;
            self.edit(pivot).red = false;
            if let Some(far) = self.child(sibling, !left) {
                self.edit(far).red = false;
            }
            self.rotate(pivot, left);
            return;
        }
        if let Some(node) = node {
            self.edit(node).red = false;
        }
    }
}

#[derive(Default)]
struct JavaCheckedMapBin {
    order: Vec<usize>,
    tree: Option<JavaCheckedMapTree>,
}

impl JavaCheckedMapBin {
    fn move_root_to_front(&mut self) {
        let Some(root) = self.tree.as_ref().and_then(|tree| tree.root) else {
            return;
        };
        let position = self
            .order
            .iter()
            .position(|id| *id == root)
            .expect("checked HashMap root belongs to its bin");
        self.order.remove(position);
        self.order.insert(0, root);
    }

    fn remove(&mut self, id: usize) -> bool {
        let position = self.order.iter().position(|&entry| entry == id)
            .expect("checked HashMap entry belongs to its bin");
        self.order.remove(position);
        let Some(tree) = &mut self.tree else { return false; };
        let small = tree.root.is_none_or(|root| {
            let links = tree.links(root);
            links.right.is_none() || links.left.is_none_or(|left| tree.links(left).left.is_none())
        });
        if self.order.is_empty() || small {
            self.tree = None;
            true
        } else {
            tree.remove_node(id);
            self.move_root_to_front();
            false
        }
    }
}

enum JavaCheckedMapValue<V> {
    Inline(V),
    Linked(std::rc::Rc<std::cell::RefCell<V>>),
}

impl<V> JavaCheckedMapValue<V> {
    fn replace(&mut self, value: V) -> V {
        match self {
            Self::Inline(current) => std::mem::replace(current, value),
            Self::Linked(current) => current.replace(value),
        }
    }
}

impl<V: Clone> JavaCheckedMapValue<V> {
    fn read(&self) -> V {
        match self {
            Self::Inline(value) => value.clone(),
            Self::Linked(value) => value.borrow().clone(),
        }
    }

    fn into_value(self) -> V {
        match self {
            Self::Inline(value) => value,
            Self::Linked(value) => value.borrow().clone(),
        }
    }
}

struct JavaCheckedMapEntry<K, V> {
    key: K,
    header: Option<JavaErasedValue>,
    spread: i32,
    value: JavaCheckedMapValue<V>,
}

impl<K: Clone, V> JavaCheckedMapEntry<K, V> {
    fn linked_view(&self) -> JavaCheckedLinkedEntry<K, V> {
        let JavaCheckedMapValue::Linked(value) = &self.value else {
            panic!("a linked map entry requires a linked map allocation");
        };
        JavaCheckedLinkedEntry { key: self.key.clone(), value: value.clone() }
    }
}

/// A live LinkedHashMap node. Its reference and last value survive removal.
pub struct JavaCheckedLinkedEntry<K, V> {
    key: K,
    value: std::rc::Rc<std::cell::RefCell<V>>,
}

impl<K: Clone, V> Clone for JavaCheckedLinkedEntry<K, V> {
    fn clone(&self) -> Self {
        Self { key: self.key.clone(), value: self.value.clone() }
    }
}

impl<K, V> JavaReferenceIdentity for JavaCheckedLinkedEntry<K, V> {
    fn java_reference_identity(&self) -> *const () {
        std::rc::Rc::as_ptr(&self.value).cast()
    }
}

impl<K, V> JavaCheckedLinkedEntry<K, V> {
    pub fn key(&self) -> K where K: Clone { self.key.clone() }
    pub fn value(&self) -> V where V: Clone { self.value.borrow().clone() }
    pub fn set_value(&self, value: V) -> V { self.value.replace(value) }
}

#[derive(Clone, Copy, Default)]
struct JavaCheckedMapOrderLinks {
    before: JavaCheckedMapLink,
    after: JavaCheckedMapLink,
}

struct JavaCheckedMapLinkedOrder {
    ends: JavaCheckedMapOrderLinks,
    entries: Vec<JavaCheckedMapOrderLinks>,
    access_order: bool,
}

impl JavaCheckedMapLinkedOrder {
    fn new(access_order: bool) -> Self {
        Self { ends: JavaCheckedMapOrderLinks::default(), entries: Vec::new(), access_order }
    }

    fn head(&self) -> JavaCheckedMapLink { self.ends.after }
    fn tail(&self) -> JavaCheckedMapLink { self.ends.before }

    fn append(&mut self, id: usize) {
        let before = self.tail();
        if id == self.entries.len() {
            self.entries.push(JavaCheckedMapOrderLinks::default());
        }
        self.entries[id] = JavaCheckedMapOrderLinks { before, after: None };
        match before {
            Some(before) => self.entries[before].after = Some(id),
            None => self.ends.after = Some(id),
        }
        self.ends.before = Some(id);
    }

    fn unlink(&mut self, id: usize) {
        let links = std::mem::take(&mut self.entries[id]);
        match links.before {
            Some(before) => self.entries[before].after = links.after,
            None => self.ends.after = links.after,
        }
        match links.after {
            Some(after) => self.entries[after].before = links.before,
            None => self.ends.before = links.before,
        }
    }

    fn after_access(&mut self, id: usize) -> bool {
        if !self.access_order || self.tail() == Some(id) { return false; }
        self.unlink(id);
        self.append(id);
        true
    }

    fn after(&self, id: usize) -> JavaCheckedMapLink { self.entries[id].after }
}

#[derive(Clone, Copy)]
enum JavaCheckedMapCursorPosition {
    Linked(usize),
    Bin(usize, usize, usize),
}

struct JavaCheckedMapState<K, V> {
    entries: Vec<Option<JavaCheckedMapEntry<K, V>>>,
    vacant_entries: Vec<usize>,
    bins: Vec<JavaCheckedMapBin>,
    initial_capacity: usize,
    load_factor: f32,
    threshold: i32,
    linked: Option<JavaCheckedMapLinkedOrder>,
    size: usize,
    revision: usize,
    // Java HashIterator observes structural commits only. The internal
    // revision also rejects unsupported writes during active map callbacks.
    structural_mod_count: i32,
}

impl<K, V> JavaCheckedMapState<K, V> {
    fn replace_linked_nodes(&mut self, order: &[usize]) where V: Clone {
        if self.linked.is_none() {
            return;
        }
        for &id in order {
            let entry = self.entries[id].as_mut().expect("live linked map entry");
            // JDK treeification and untreeification publish replacement nodes.
            let value = entry.value.read();
            entry.value = JavaCheckedMapValue::Linked(std::rc::Rc::new(std::cell::RefCell::new(value)));
        }
    }

    fn threshold_for_capacity(&self, capacity: usize) -> i32 {
        let next = capacity as f32 * self.load_factor;
        if capacity < JAVA_CHECKED_MAP_MAX_CAPACITY && next < JAVA_CHECKED_MAP_MAX_CAPACITY as f32 {
            next as i32
        } else {
            i32::MAX
        }
    }

    fn allocate_initial_bins(&mut self) -> Result<(), JavaException> {
        if self.bins.is_empty() {
            self.bins.try_reserve_exact(self.initial_capacity).map_err(|_| {
                JavaException::from_constructor("OutOfMemoryError", None, None)
            })?;
            self.bins.resize_with(self.initial_capacity, JavaCheckedMapBin::default);
            self.threshold = self.threshold_for_capacity(self.initial_capacity);
        }
        Ok(())
    }

    fn entry(&self, id: usize) -> &JavaCheckedMapEntry<K, V> {
        self.entries[id].as_ref().expect("live checked HashMap entry")
    }

    fn insert_entry(&mut self, entry: JavaCheckedMapEntry<K, V>) -> usize {
        let id = if let Some(id) = self.vacant_entries.pop() {
            self.entries[id] = Some(entry);
            id
        } else {
            let id = self.entries.len();
            self.entries.push(Some(entry));
            id
        };
        if let Some(linked) = &mut self.linked { linked.append(id); }
        id
    }

    fn after_access(&mut self, id: usize) {
        if self.linked.as_mut().is_some_and(|linked| linked.after_access(id)) {
            self.revision = self.revision.wrapping_add(1);
            self.structural_mod_count = self.structural_mod_count.wrapping_add(1);
        }
    }

    fn queue_next_key_bin(&self, next_bin: &mut usize) -> Option<(usize, usize, usize)> {
        let remaining = self.bins.get(*next_bin..)?;
        let (offset, id) = remaining.iter().enumerate().find_map(|(offset, bin)| {
            bin.order.first().copied().map(|id| (offset, id))
        })?;
        let bucket = *next_bin + offset;
        *next_bin = bucket + 1;
        Some((bucket, 0, id))
    }
}

/// The native local allocation for a checked typed HashMap. Cloning the
/// handle preserves Java map identity and shares all later writes.
pub struct JavaCheckedHashMap<K, V>(
    std::rc::Rc<std::cell::RefCell<JavaCheckedMapState<K, V>>>,
    Option<std::rc::Rc<JavaLinkedMapSourceView<K, V>>>,
);

struct JavaLinkedMapSourceView<K, V> {
    identity: *const (),
    remove_eldest: Box<dyn Fn(JavaCheckedLinkedEntry<K, V>) -> Result<bool, JavaException>>,
}

impl<K, V> Clone for JavaCheckedHashMap<K, V> {
    fn clone(&self) -> Self {
        Self(self.0.clone(), self.1.clone())
    }
}

impl<K, V> JavaReferenceIdentity for JavaCheckedHashMap<K, V> {
    fn java_reference_identity(&self) -> *const () {
        self.1.as_ref().map_or_else(|| std::rc::Rc::as_ptr(&self.0).cast(), |view| view.identity)
    }
}

impl<K, V> JavaCheckedHashMap<K, V> {
    pub fn new() -> Self {
        Self::with_table_policy(JAVA_CHECKED_MAP_DEFAULT_CAPACITY, 0.75)
    }

    /// Validate the selected stock constructor without allocating the table.
    pub fn with_capacity_and_load_result(capacity: i32, load_factor: f32) -> Result<Self, JavaException> {
        if capacity < 0 {
            return Err(JavaException::new("IllegalArgumentException", format!("Illegal initial capacity: {capacity}")));
        }
        if load_factor <= 0.0 || load_factor.is_nan() {
            let load_factor = java_float_to_string(load_factor);
            return Err(JavaException::new("IllegalArgumentException", format!("Illegal load factor: {load_factor}")));
        }
        let capacity = (capacity as usize).min(JAVA_CHECKED_MAP_MAX_CAPACITY).next_power_of_two();
        Ok(Self::with_table_policy(capacity, load_factor))
    }

    pub fn with_linked_order_result(
        capacity: i32, load_factor: f32, access_order: bool,
    ) -> Result<Self, JavaException> {
        let map = Self::with_capacity_and_load_result(capacity, load_factor)?;
        map.0.borrow_mut().linked = Some(JavaCheckedMapLinkedOrder::new(access_order));
        Ok(map)
    }

    pub fn with_linked_source<O: 'static>(
        mut self, owner: std::rc::Rc<O>,
        remove_eldest: impl Fn(&std::rc::Rc<O>, JavaCheckedLinkedEntry<K, V>) -> Result<bool, JavaException> + 'static,
    ) -> Self {
        assert!(self.0.borrow().linked.is_some(), "linked source view requires a linked map allocation");
        let identity = std::rc::Rc::as_ptr(&owner).cast();
        self.1 = Some(std::rc::Rc::new(JavaLinkedMapSourceView {
            identity,
            remove_eldest: Box::new(move |entry| remove_eldest(&owner, entry)),
        }));
        self
    }

    fn with_table_policy(initial_capacity: usize, load_factor: f32) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            JavaCheckedMapState {
                entries: Vec::new(),
                vacant_entries: Vec::new(),
                bins: Vec::new(),
                initial_capacity,
                load_factor,
                threshold: 0,
                linked: None,
                size: 0,
                revision: 0,
                structural_mod_count: 0,
            },
        )), None)
    }

    pub fn len(&self) -> usize {
        self.0.borrow().size
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn key_array_headers_result(&self) -> Result<Vec<Option<JavaErasedValue>>, JavaException> {
        let state = self.0.borrow();
        let mut keys = vec![None; state.size];
        if state.size != 0 {
            let mut store = |index, id| {
                let destination = keys.get_mut(index).ok_or_else(|| JavaException::new(
                    "ArrayIndexOutOfBoundsException",
                    format!("Index {index} out of bounds for length {}", state.size),
                ))?;
                *destination = state.entry(id).header.clone();
                Ok::<_, JavaException>(())
            };
            if let Some(linked) = &state.linked {
                for (index, id) in std::iter::successors(linked.head(), |id| linked.after(*id)).enumerate() {
                    store(index, id)?;
                }
            } else {
                for (index, &id) in state.bins.iter().flat_map(|bin| &bin.order).enumerate() {
                    store(index, id)?;
                }
            }
        }
        Ok(keys)
    }

    fn entry_results<T>(
        &self,
        copy: fn(&JavaCheckedMapEntry<K, V>) -> T,
    ) -> impl Iterator<Item = Result<T, JavaException>> + use<K, V, T> {
        let map = self.clone();
        let mut next_bin = 0;
        let (expected, mut queued) = {
            let state = map.0.borrow();
            let next = match &state.linked {
                Some(linked) => linked.head().map(JavaCheckedMapCursorPosition::Linked),
                None if state.size != 0 => state.queue_next_key_bin(&mut next_bin)
                    .map(|(bin, position, id)| JavaCheckedMapCursorPosition::Bin(bin, position, id)),
                None => None,
            };
            (state.structural_mod_count, next)
        };
        std::iter::from_fn(move || {
            // Java checks hasNext first. An exhausted cursor does not check
            // modCount again, even if the most recent consumer changed the map.
            let position = queued.take()?;
            let state = map.0.borrow();
            if state.structural_mod_count != expected {
                return Some(Err(JavaException::from_open_cause_constructor("ConcurrentModificationException", None)));
            }
            let id = match position {
                JavaCheckedMapCursorPosition::Linked(id) => {
                    let linked = state.linked.as_ref().expect("checked linked map order");
                    queued = linked.after(id).map(JavaCheckedMapCursorPosition::Linked);
                    id
                }
                JavaCheckedMapCursorPosition::Bin(bucket, position, id) => {
                    let order = &state.bins[bucket].order;
                    assert_eq!(order.get(position), Some(&id),
                        "unsupported checked HashMap cursor: chain reordered without a structural commit");
                    // A failed initial treeification has already appended to
                    // this chain without committing modCount.
                    queued = order.get(position + 1).copied()
                        .map(|next| (bucket, position + 1, next))
                        .or_else(|| state.queue_next_key_bin(&mut next_bin))
                        .map(|(bin, position, id)| JavaCheckedMapCursorPosition::Bin(bin, position, id));
                    id
                }
            };
            Some(Ok(copy(state.entry(id))))
        })
    }

    /// Retain the typed key and its original header before running compareTo.
    fn tree_set_key_results(
        &self,
    ) -> impl Iterator<Item = Result<(K, Option<JavaErasedValue>), JavaException>> + use<K, V>
    where
        K: Clone,
    {
        self.entry_results(|entry| (entry.key.clone(), entry.header.clone()))
    }

    /// Immediate key and value reads before the selected loop body can run Java.
    pub fn entry_pairs_for_immediate_read(
        &self,
    ) -> impl Iterator<Item = Result<(K, V), JavaException>> + use<K, V>
    where
        K: Clone,
        V: Clone,
    {
        self.entry_results(|entry| (entry.key.clone(), entry.value.read()))
    }

    pub fn linked_entries(&self) -> impl Iterator<Item = Result<JavaCheckedLinkedEntry<K, V>, JavaException>> + use<K, V>
    where K: Clone,
    {
        assert!(self.0.borrow().linked.is_some(), "linked map entries require a linked map allocation");
        self.entry_results(JavaCheckedMapEntry::linked_view)
    }

    /// Copy the original typed key headers in the current table traversal order.
    pub fn keys_snapshot(&self) -> Vec<K>
    where
        K: JavaCheckedHashMapKey,
    {
        let state = self.0.borrow();
        if let Some(linked) = &state.linked {
            return std::iter::successors(linked.head(), |id| linked.after(*id))
                .map(|id| state.entry(id).key.clone()).collect();
        }
        state
            .bins
            .iter()
            .flat_map(|bin| &bin.order)
            .map(|&id| state.entry(id).key.clone())
            .collect()
    }
}

struct JavaCheckedMapQuery<K> {
    key: K,
    header: Option<JavaErasedValue>,
    spread: i32,
}

impl<K: JavaCheckedHashMapKey> JavaCheckedMapQuery<K> {
    fn new(key: K) -> Result<Self, JavaException> {
        let header = key.clone().into_list_query_header();
        let spread = JavaCheckedMapObjectQuery::new(header.as_ref())?.spread;
        Ok(Self {
            key,
            header,
            spread,
        })
    }

    fn object(&self) -> JavaCheckedMapObjectQuery<'_> {
        JavaCheckedMapObjectQuery {
            header: self.header.as_ref(),
            spread: self.spread,
        }
    }

    fn tree_direction(&self, other: &Self) -> Result<bool, JavaException> {
        let direction = match self.spread.cmp(&other.spread) {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Greater => false,
            std::cmp::Ordering::Equal => match self.key.java_map_comparable_result(&other.key)? {
                Some(comparison) if comparison != 0 => comparison < 0,
                _ => self.tie_break_left(other),
            },
        };
        Ok(direction)
    }

    fn tie_break_left(&self, other: &Self) -> bool {
        if let (Some(left), Some(right)) = (&self.header, &other.header) {
            let left = java_erased_any_class_known(left)
                .expect("unsupported checked Java HashMap tie: missing incoming runtime class");
            let right = java_erased_any_class_known(right)
                .expect("unsupported checked Java HashMap tie: missing stored runtime class");
            let left = left.get_name();
            let right = right.get_name();
            match left.encode_utf16().cmp(right.encode_utf16()) {
                std::cmp::Ordering::Less => return true,
                std::cmp::Ordering::Greater => return false,
                std::cmp::Ordering::Equal => {}
            }
        }
        java_system_identity_hash_code(self.header.as_ref())
            <= java_system_identity_hash_code(other.header.as_ref())
    }
}

#[derive(Clone, Copy)]
struct JavaCheckedMapObjectQuery<'header> {
    header: Option<&'header JavaErasedValue>,
    spread: i32,
}

impl<'header> JavaCheckedMapObjectQuery<'header> {
    fn new(header: Option<&'header JavaErasedValue>) -> Result<Self, JavaException> {
        let hash =
            JavaObjectHashQuery::try_from_erased(header.map(|value| value as &dyn std::any::Any))
                .expect(
                    "unsupported checked Java HashMap key: missing original hashCode projection",
                )
                .hash_result()?;
        Ok(Self {
            header,
            spread: hash ^ ((hash as u32 >> 16) as i32),
        })
    }

    fn matches(self, other: Option<&JavaErasedValue>) -> Result<bool, JavaException> {
        let Some(header) = self.header else {
            return Ok(other.is_none());
        };
        if other.is_some_and(|stored| {
            header.java_reference_identity() == stored.java_reference_identity()
        }) {
            return Ok(true);
        }
        let query = JavaObjectEqualsQuery::try_from_erased(Some(header))
            .expect("unsupported checked Java HashMap key: missing original equals projection");
        query.matches_result(other)
    }
}

/// HashMap compares only a key whose original runtime class directly declares
/// Comparable of itself, and only against a key with that exact same class.
pub(crate) fn java_hash_map_compare_headers(
    incoming: &JavaErasedValue,
    stored: &JavaErasedValue,
) -> Result<Option<i32>, JavaException> {
    let require_class = |value: &JavaErasedValue| {
        java_erased_any_class_known(value)
            .expect("unsupported checked Java HashMap query: unknown original key class")
    };
    let left = require_class(incoming);
    let right = require_class(stored);
    let identity = left.original_reference_identity().zip(right.original_reference_identity())
        .expect("unsupported checked Java HashMap query: missing original key Class identity");
    if identity.0 != identity.1 {
        return Ok(None);
    }
    fn compare_native<K: JavaCheckedHashMapKey + std::any::Any>(
        incoming: &JavaErasedValue,
        stored: &JavaErasedValue,
    ) -> Result<Option<i32>, JavaException> {
        let incoming = java_erased_object_downcast_ref::<K, _>(incoming)
            .expect("unsupported checked Java HashMap query: missing incoming native key");
        let stored = java_erased_object_downcast_ref::<K, _>(stored)
            .expect("unsupported checked Java HashMap query: missing stored native key");
        incoming.java_map_comparable_result(stored)
    }
    match left.get_name().as_str() {
        "java.lang.String" => compare_native::<JavaString>(incoming, stored),
        "java.lang.Byte" => compare_native::<JavaBoxedByte>(incoming, stored),
        "java.lang.Short" => compare_native::<JavaBoxedShort>(incoming, stored),
        "java.lang.Integer" => compare_native::<JavaBoxedInteger>(incoming, stored),
        "java.lang.Long" => compare_native::<JavaBoxedLong>(incoming, stored),
        "java.lang.Float" => compare_native::<JavaBoxedFloat>(incoming, stored),
        "java.lang.Double" => compare_native::<JavaBoxedDouble>(incoming, stored),
        name => {
            if java_source_interface_projection::<JavaHashMapComparableClass, _>(incoming).is_some() {
                let operation = java_source_interface_projection::<Box<dyn JavaCanonicalComparable>, _>(incoming)
                    .expect("checked Java HashMap Comparable class lost its original operation");
                return operation.java_compare_to_object(Some(stored)).map(Some);
            }
            match JavaClass::<()>::literal("java.lang.Comparable").is_assignable_from(&left) {
                Ok(false) => Ok(None),
                _ => panic!("unsupported checked Java HashMap query: missing Comparable<{name}> class declaration proof"),
            }
        }
    }
}

enum JavaCheckedMapPut {
    Present(usize),
    Append,
    TreeChild { parent: usize, left: bool },
}

impl<K: JavaCheckedHashMapKey, V: Clone> JavaCheckedHashMap<K, V> {
    const MIN_TREE_CAPACITY: usize = 64;
    const TREEIFY_AFTER_NODES: usize = 8;
    const UNTREEIFY_AT_NODES: usize = 6;

    fn verify_revision(&self, expected: usize) {
        assert_eq!(
            self.0.borrow().revision,
            expected,
            "unsupported checked Java HashMap callback: mutation of the active map",
        );
    }

    fn query(&self, key: K, revision: usize) -> Result<JavaCheckedMapQuery<K>, JavaException> {
        let query = JavaCheckedMapQuery::new(key)?;
        self.verify_revision(revision);
        Ok(query)
    }

    fn candidate(&self, id: usize) -> JavaCheckedMapQuery<K> {
        let state = self.0.borrow();
        let entry = state.entry(id);
        JavaCheckedMapQuery {
            key: entry.key.clone(),
            header: entry.header.clone(),
            spread: entry.spread,
        }
    }

    fn matches(
        &self,
        query: JavaCheckedMapObjectQuery<'_>,
        id: usize,
        revision: usize,
    ) -> Result<bool, JavaException> {
        let header = {
            let state = self.0.borrow();
            let entry = state.entry(id);
            if entry.spread != query.spread {
                return Ok(false);
            }
            entry.header.clone()
        };
        let matched = query.matches(header.as_ref())?;
        self.verify_revision(revision);
        Ok(matched)
    }

    fn comparable(
        &self,
        query: &JavaCheckedMapQuery<K>,
        stored: &JavaCheckedMapQuery<K>,
        revision: usize,
    ) -> Result<i32, JavaException> {
        let direction = query
            .key
            .java_map_comparable_result(&stored.key)?
            .unwrap_or(0);
        self.verify_revision(revision);
        Ok(direction)
    }

    fn bin_index(spread: i32, capacity: usize) -> usize {
        (spread as u32 as usize) & (capacity - 1)
    }

    fn links(&self, bucket: usize, id: usize) -> JavaCheckedMapTreeLinks {
        self.0.borrow().bins[bucket]
            .tree
            .as_ref()
            .expect("checked HashMap tree bin")
            .links(id)
    }

    fn find_tree(
        &self,
        bucket: usize,
        current: JavaCheckedMapLink,
        query: &JavaCheckedMapQuery<K>,
        revision: usize,
    ) -> Result<JavaCheckedMapLink, JavaException> {
        self.find_probe_tree(bucket, current, query.object(), revision, &|stored| {
            query.key.java_map_comparable_result(stored)
        })
    }

    fn find_probe_tree(
        &self,
        bucket: usize,
        mut current: JavaCheckedMapLink,
        query: JavaCheckedMapObjectQuery<'_>,
        revision: usize,
        compare: &impl Fn(&K) -> Result<Option<i32>, JavaException>,
    ) -> Result<JavaCheckedMapLink, JavaException> {
        while let Some(id) = current {
            let stored = self.candidate(id);
            let links = self.links(bucket, id);
            current = match query.spread.cmp(&stored.spread) {
                std::cmp::Ordering::Less => links.left,
                std::cmp::Ordering::Greater => links.right,
                std::cmp::Ordering::Equal => {
                    if self.matches(query, id, revision)? {
                        return Ok(Some(id));
                    }
                    match (links.left, links.right) {
                        (None, right) => right,
                        (left, None) => left,
                        (left, right) => {
                            let direction = compare(&stored.key)?.unwrap_or(0);
                            self.verify_revision(revision);
                            match direction.cmp(&0) {
                                std::cmp::Ordering::Less => left,
                                std::cmp::Ordering::Greater => right,
                                std::cmp::Ordering::Equal => {
                                    if let Some(found) = self
                                        .find_probe_tree(bucket, right, query, revision, compare)?
                                    {
                                        return Ok(Some(found));
                                    }
                                    left
                                }
                            }
                        }
                    }
                }
            };
        }
        Ok(None)
    }

    fn initialized_table(&self) -> Option<(usize, usize)> {
        let state = self.0.borrow();
        (!state.bins.is_empty()).then_some((state.bins.len(), state.revision))
    }

    fn lookup(&self, key: &K) -> Result<JavaCheckedMapLink, JavaException> {
        // OpenJDK getNode does not hash a key until the table exists.
        let Some((capacity, revision)) = self.initialized_table() else {
            return Ok(None);
        };
        let query = self.query(key.clone(), revision)?;
        self.lookup_probe(query.object(), capacity, revision, |stored| {
            key.java_map_comparable_result(stored)
        })
    }

    fn lookup_probe(
        &self,
        query: JavaCheckedMapObjectQuery<'_>,
        capacity: usize,
        revision: usize,
        compare: impl Fn(&K) -> Result<Option<i32>, JavaException>,
    ) -> Result<JavaCheckedMapLink, JavaException> {
        let bucket = Self::bin_index(query.spread, capacity);
        let (order, root) = {
            let state = self.0.borrow();
            let bin = &state.bins[bucket];
            (
                bin.order.clone(),
                bin.tree.as_ref().and_then(|tree| tree.root),
            )
        };
        let Some((&head, tail)) = order.split_first() else {
            return Ok(None);
        };
        if self.matches(query, head, revision)? {
            return Ok(Some(head));
        }
        if root.is_some() {
            return self.find_probe_tree(bucket, root, query, revision, &compare);
        }
        for &id in tail {
            if self.matches(query, id, revision)? {
                return Ok(Some(id));
            }
        }
        Ok(None)
    }

    pub fn get_result(&self, key: &K) -> Result<Option<V>, JavaException> {
        Ok(self.lookup(key)?.map(|id| self.read_value_after_access(id)))
    }

    fn read_value_after_access(&self, id: usize) -> V {
        let mut state = self.0.borrow_mut();
        state.after_access(id);
        state.entry(id).value.read()
    }

    pub fn get_or_default_result(&self, key: &K, default: V) -> Result<V, JavaException> {
        Ok(self.get_result(key)?.unwrap_or(default))
    }

    pub fn contains_key_result(&self, key: &K) -> Result<bool, JavaException> {
        self.lookup(key).map(|entry| entry.is_some())
    }

    fn find_put(
        &self,
        bucket: usize,
        query: &JavaCheckedMapQuery<K>,
        revision: usize,
    ) -> Result<JavaCheckedMapPut, JavaException> {
        let (order, root) = {
            let state = self.0.borrow();
            let bin = &state.bins[bucket];
            (
                bin.order.clone(),
                bin.tree.as_ref().and_then(|tree| tree.root),
            )
        };
        let Some((&head, tail)) = order.split_first() else {
            return Ok(JavaCheckedMapPut::Append);
        };
        if self.matches(query.object(), head, revision)? {
            return Ok(JavaCheckedMapPut::Present(head));
        }

        let Some(mut id) = root else {
            for &id in tail {
                if self.matches(query.object(), id, revision)? {
                    return Ok(JavaCheckedMapPut::Present(id));
                }
            }
            return Ok(JavaCheckedMapPut::Append);
        };
        let mut searched = false;
        loop {
            let stored = self.candidate(id);
            let links = self.links(bucket, id);
            let left = match query.spread.cmp(&stored.spread) {
                std::cmp::Ordering::Less => true,
                std::cmp::Ordering::Greater => false,
                std::cmp::Ordering::Equal => {
                    if self.matches(query.object(), id, revision)? {
                        return Ok(JavaCheckedMapPut::Present(id));
                    }
                    let direction = self.comparable(query, &stored, revision)?;
                    if direction != 0 {
                        direction < 0
                    } else {
                        if !searched {
                            searched = true;
                            if let Some(found) =
                                self.find_tree(bucket, links.left, query, revision)?
                            {
                                return Ok(JavaCheckedMapPut::Present(found));
                            }
                            if let Some(found) =
                                self.find_tree(bucket, links.right, query, revision)?
                            {
                                return Ok(JavaCheckedMapPut::Present(found));
                            }
                        }
                        query.tie_break_left(&stored)
                    }
                }
            };
            match if left { links.left } else { links.right } {
                Some(child) => id = child,
                None => return Ok(JavaCheckedMapPut::TreeChild { parent: id, left }),
            }
        }
    }

    fn treeify(&self, bucket: usize, revision: usize) -> Result<(), JavaException> {
        let order = self.0.borrow().bins[bucket].order.clone();
        let mut tree = JavaCheckedMapTree::default();
        for added in order {
            let query = self.candidate(added);
            let mut cursor = tree.root;
            let mut parent = None;
            let mut left = false;
            while let Some(id) = cursor {
                let other = self.candidate(id);
                // Treeification orders existing linked entries. It does not
                // repeat their key equality checks or rehash stored headers.
                left = query.tree_direction(&other)?;
                self.verify_revision(revision);
                parent = Some(id);
                cursor = tree.child(id, left);
            }
            tree.insert(added, parent, left);
        }
        let mut state = self.0.borrow_mut();
        let bin = &mut state.bins[bucket];
        bin.tree = Some(tree);
        bin.move_root_to_front();
        Ok(())
    }

    fn resize(&self, revision: usize) -> Result<(), JavaException> {
        let pending = {
            let mut state = self.0.borrow_mut();
            let capacity = state.bins.len();
            if capacity == JAVA_CHECKED_MAP_MAX_CAPACITY {
                state.threshold = i32::MAX;
                return Ok(());
            }
            let new_capacity = capacity * 2;
            let doubled = capacity >= JAVA_CHECKED_MAP_DEFAULT_CAPACITY
                && new_capacity < JAVA_CHECKED_MAP_MAX_CAPACITY;
            let threshold = if doubled && state.threshold != 0 {
                state.threshold.wrapping_shl(1)
            } else {
                state.threshold_for_capacity(new_capacity)
            };
            let mut grown = Vec::new();
            grown.try_reserve_exact(new_capacity).map_err(|_| {
                JavaException::from_constructor("OutOfMemoryError", None, None)
            })?;
            grown.resize_with(new_capacity, JavaCheckedMapBin::default);
            let mut pending = Vec::new();
            for (bucket, old) in std::mem::take(&mut state.bins).into_iter().enumerate() {
                let higher = bucket + capacity;
                for id in old.order {
                    let target = Self::bin_index(state.entry(id).spread, grown.len());
                    grown[target].order.push(id);
                }
                if let Some(tree) = old.tree {
                    let lower_size = grown[bucket].order.len();
                    let higher_size = grown[higher].order.len();
                    if lower_size <= Self::UNTREEIFY_AT_NODES {
                        state.replace_linked_nodes(&grown[bucket].order);
                    }
                    if higher_size <= Self::UNTREEIFY_AT_NODES {
                        state.replace_linked_nodes(&grown[higher].order);
                    }
                    if lower_size > Self::UNTREEIFY_AT_NODES {
                        if higher_size == 0 {
                            grown[bucket].tree = Some(tree);
                            continue;
                        }
                        pending.push(bucket);
                    }
                    if higher_size > Self::UNTREEIFY_AT_NODES {
                        if lower_size == 0 {
                            grown[higher].tree = Some(tree);
                        } else {
                            pending.push(higher);
                        }
                    }
                }
            }
            state.bins = grown;
            state.threshold = threshold;
            pending
        };
        for bucket in pending {
            self.treeify(bucket, revision)?;
        }
        Ok(())
    }

    fn put(&self, key: K, value: V, replace_present: bool) -> Result<Option<V>, JavaException> {
        let revision = self.0.borrow().revision;
        let query = self.query(key, revision)?;
        let bucket = {
            let mut state = self.0.borrow_mut();
            state.allocate_initial_bins()?;
            Self::bin_index(query.spread, state.bins.len())
        };
        let action = self.find_put(bucket, &query, revision)?;
        let (treeify, revision) = {
            let mut state = self.0.borrow_mut();
            if let JavaCheckedMapPut::Present(id) = action {
                if replace_present {
                    state.revision = state.revision.wrapping_add(1);
                    let entry = state.entries[id].as_mut().expect("live checked HashMap entry");
                    let old = entry.value.replace(value);
                    state.after_access(id);
                    return Ok(Some(old));
                }
                state.after_access(id);
                return Ok(Some(state.entry(id).value.read()));
            }
            let value = if state.linked.is_some() {
                JavaCheckedMapValue::Linked(std::rc::Rc::new(std::cell::RefCell::new(value)))
            } else {
                JavaCheckedMapValue::Inline(value)
            };
            let id = state.insert_entry(JavaCheckedMapEntry {
                key: query.key,
                header: query.header,
                spread: query.spread,
                value,
            });
            let bin = &mut state.bins[bucket];
            let treeify = match action {
                JavaCheckedMapPut::Append => {
                    let treeify = bin.order.len() >= Self::TREEIFY_AFTER_NODES;
                    bin.order.push(id);
                    treeify
                }
                JavaCheckedMapPut::TreeChild { parent, left } => {
                    let position = bin
                        .order
                        .iter()
                        .position(|&id| id == parent)
                        .expect("checked HashMap parent belongs to its bin");
                    bin.order.insert(position + 1, id);
                    bin.tree.as_mut().expect("checked HashMap tree bin").insert(
                        id,
                        Some(parent),
                        left,
                    );
                    bin.move_root_to_front();
                    false
                }
                JavaCheckedMapPut::Present(_) => unreachable!(),
            };
            state.revision = state.revision.wrapping_add(1);
            (treeify, state.revision)
        };
        if treeify {
            let capacity = self.0.borrow().bins.len();
            if capacity < Self::MIN_TREE_CAPACITY {
                self.resize(revision)?;
            } else {
                let mut state = self.0.borrow_mut();
                if state.linked.is_some() {
                    let order = state.bins[bucket].order.clone();
                    state.replace_linked_nodes(&order);
                }
                drop(state);
                self.treeify(bucket, revision)?;
            }
        }
        let grow = {
            let mut state = self.0.borrow_mut();
            // Stock putVal commits modCount and size after the initial
            // treeify attempt, before any size-triggered resize.
            state.structural_mod_count = state.structural_mod_count.wrapping_add(1);
            state.size += 1;
            (state.size as i32) > state.threshold
        };
        if grow {
            self.resize(revision)?;
        }
        Ok(None)
    }

    pub fn put_result(&self, key: K, value: V) -> Result<Option<V>, JavaException> {
        if let Some(view) = &self.1 {
            self.put_linked_with_eldest_result(key, value, |entry| (view.remove_eldest)(entry))
        } else {
            self.put(key, value, true)
        }
    }

    pub fn put_linked_with_eldest_result(
        &self, key: K, value: V,
        remove_eldest: impl FnOnce(JavaCheckedLinkedEntry<K, V>) -> Result<bool, JavaException>,
    ) -> Result<Option<V>, JavaException> {
        assert!(self.0.borrow().linked.is_some(), "eldest callback requires a linked map allocation");
        let replaced = self.put(key, value, true)?;
        if replaced.is_some() {
            return Ok(replaced);
        }
        let eldest = {
            let state = self.0.borrow();
            state.linked.as_ref().and_then(JavaCheckedMapLinkedOrder::head)
                .map(|head| state.entry(head).linked_view())
        };
        if let Some(eldest) = eldest {
            let key = eldest.key();
            if remove_eldest(eldest)? {
                self.remove_result(&key)?;
            }
        }
        Ok(None)
    }

    fn remove_entry(&self, id: usize) -> V {
        // All Java key callbacks have finished. Unlink by the selected index
        // so deletion and rebalancing invoke no additional user comparisons.
        let removed = {
            let mut state = self.0.borrow_mut();
            let bucket = Self::bin_index(state.entry(id).spread, state.bins.len());
            if state.bins[bucket].remove(id) && state.linked.is_some() {
                let order = state.bins[bucket].order.clone();
                state.replace_linked_nodes(&order);
            }
            let removed = state.entries[id].take().expect("live checked HashMap entry");
            if let Some(linked) = &mut state.linked { linked.unlink(id); }
            state.vacant_entries.push(id);
            state.size -= 1;
            state.revision = state.revision.wrapping_add(1);
            state.structural_mod_count = state.structural_mod_count.wrapping_add(1);
            removed
        };
        removed.value.into_value()
    }

    pub fn remove_result(&self, key: &K) -> Result<Option<V>, JavaException> {
        // HashMap.remove hashes its argument even before table allocation.
        // Capture the table revision afterward, once the callback has returned.
        let query = JavaCheckedMapQuery::new(key.clone())?;
        let Some((capacity, revision)) = self.initialized_table() else { return Ok(None); };
        let entry = self.lookup_probe(query.object(), capacity, revision, |stored| {
            key.java_map_comparable_result(stored)
        })?;
        Ok(entry.map(|id| self.remove_entry(id)))
    }
}

/// The selected sequential two-argument collector with a nonnull boxed
/// Integer value mapper. The producer owns mapper order and boxing. It only
/// admits key display through the ordinary Java Object text contract.
pub fn java_collect_checked_integer_map_result<K: JavaCheckedHashMapKey>(
    pairs: impl Iterator<Item = Result<(K, JavaBoxedInteger), JavaException>>,
) -> Result<JavaCheckedHashMap<K, JavaBoxedInteger>, JavaException> {
    let map = JavaCheckedHashMap::new();
    for pair in pairs {
        let (key, value) = pair?;
        if let Some(previous) = map.put(key.clone(), value.clone(), false)? {
            let mut message = JavaUtf16::from_scalar("Duplicate key ");
            let text = match key.into_list_query_header() {
                Some(header) => java_erased_any_to_string_result(&header)?,
                None => JavaString::from("null"),
            };
            message.push_text(text.payload());
            message.push_text(&JavaUtf16::from_scalar(&format!(
                " (attempted merging values {} and {})",
                previous.java_numeric_text(),
                value.java_numeric_text(),
            )));
            return Err(JavaException::new(
                "java.lang.IllegalStateException",
                JavaString::from_payload(message),
            ));
        }
    }
    Ok(map)
}

impl<K: JavaCheckedHashMapKey, V: Clone> JavaCheckedHashMap<K, V> {
    fn lookup_object(
        &self,
        key: Option<&JavaErasedValue>,
    ) -> Result<JavaCheckedMapLink, JavaException> {
        let Some((capacity, revision)) = self.initialized_table() else {
            return Ok(None);
        };
        let query = JavaCheckedMapObjectQuery::new(key)?;
        self.verify_revision(revision);
        self.lookup_object_probe(query, capacity, revision)
    }

    fn lookup_object_probe(&self, query: JavaCheckedMapObjectQuery<'_>, capacity: usize, revision: usize)
        -> Result<JavaCheckedMapLink, JavaException>
    {
        self.lookup_probe(query, capacity, revision, |stored| {
            let Some(incoming) = query.header else { return Ok(None); };
            let Some(stored) = stored.clone().into_list_query_header() else { return Ok(None); };
            java_hash_map_compare_headers(incoming, &stored)
        })
    }

    pub fn get_object_result(
        &self,
        key: Option<&JavaErasedValue>,
    ) -> Result<Option<V>, JavaException> {
        Ok(self.lookup_object(key)?.map(|id| self.read_value_after_access(id)))
    }

    pub fn remove_object_result(
        &self,
        key: Option<&JavaErasedValue>,
    ) -> Result<Option<V>, JavaException> {
        let query = JavaCheckedMapObjectQuery::new(key)?;
        let Some((capacity, revision)) = self.initialized_table() else { return Ok(None); };
        let entry = self.lookup_object_probe(query, capacity, revision)?;
        Ok(entry.map(|id| self.remove_entry(id)))
    }

    pub fn contains_key_object_result(
        &self,
        key: Option<&JavaErasedValue>,
    ) -> Result<bool, JavaException> {
        self.lookup_object(key).map(|entry| entry.is_some())
    }
}
