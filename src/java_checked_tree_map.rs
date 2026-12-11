/// An owning local TreeMap allocation. Ordering and reference copying are
/// separate: comparisons can execute Java code, while copies retain headers.
pub struct JavaCheckedTreeMap<K, V> {
    state: std::rc::Rc<std::cell::RefCell<JavaCheckedTreeMapState<K, V>>>,
}

struct JavaCheckedTreeMapState<K, V> {
    comparator: Option<Comparator<Option<K>>>,
    key_header: fn(&K) -> JavaErasedValue,
    tree: JavaCheckedMapTree,
    entries: Vec<Option<(Option<K>, V)>>,
    free: Vec<usize>,
    retired: std::collections::HashSet<usize>,
    cursor_pins: std::collections::HashMap<usize, usize>,
    active_operations: usize,
    reentered_structure: bool,
    size: i32,
    structural_mod_count: i32,
    collection_identities: [std::cell::OnceCell<std::rc::Rc<()>>; 3],
}

enum JavaCheckedTreeMapQuery<K> {
    Comparator(Comparator<Option<K>>),
    Natural(JavaNaturalOrderReceiver),
}

/// Positive typed recovery carried by the original erased Java key header.
/// The weak token identifies its producing table, without retaining the map.
struct JavaCheckedTreeSnapshotKey<K> {
    table: std::rc::Weak<()>,
    key: K,
}

enum JavaCheckedTreeMapPosition {
    Present(usize),
    Vacant { parent: Option<usize>, left: bool },
}

impl<K, V> Clone for JavaCheckedTreeMap<K, V> {
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
        }
    }
}

impl<K, V> JavaReferenceIdentity for JavaCheckedTreeMap<K, V> {
    fn java_reference_identity(&self) -> *const () {
        std::rc::Rc::as_ptr(&self.state).cast()
    }
}

impl<K, V> JavaCheckedTreeMap<K, V> {
    pub fn new(key_header: fn(&K) -> JavaErasedValue) -> Self {
        Self::with_comparator(None, key_header)
    }

    pub fn with_comparator(
        comparator: Option<Comparator<Option<K>>>,
        key_header: fn(&K) -> JavaErasedValue,
    ) -> Self {
        Self::from_state(JavaCheckedTreeMapState {
            comparator,
            key_header,
            tree: JavaCheckedMapTree::default(),
            entries: Vec::new(),
            free: Vec::new(),
            retired: Default::default(),
            cursor_pins: Default::default(),
            active_operations: 0,
            reentered_structure: false,
            size: 0,
            structural_mod_count: 0,
            collection_identities: Default::default(),
        })
    }

    fn from_state(state: JavaCheckedTreeMapState<K, V>) -> Self {
        Self {
            state: std::rc::Rc::new(std::cell::RefCell::new(state)),
        }
    }

    pub fn comparator(&self) -> Option<Comparator<Option<K>>> {
        self.state.borrow().comparator.clone()
    }

    pub fn len(&self) -> i32 {
        self.state.borrow().size
    }

    fn operation(&self) -> JavaCheckedTreeMapOperation<'_, K, V> {
        self.state.borrow_mut().active_operations += 1;
        JavaCheckedTreeMapOperation(&self.state)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl<K: Clone, V> JavaCheckedTreeMap<K, V> {
    fn locate(
        &self,
        key: &Option<K>,
        inserting: bool,
    ) -> Result<JavaCheckedTreeMapPosition, JavaException> {
        let (root, comparator, key_header) = {
            let state = self.state.borrow();
            (state.tree.root, state.comparator.clone(), state.key_header)
        };
        let query = if let Some(comparator) = comparator {
            JavaCheckedTreeMapQuery::Comparator(comparator)
        } else {
            let key = key.as_ref().ok_or_else(|| {
                JavaException::from_constructor("NullPointerException", None, None)
            })?;
            JavaCheckedTreeMapQuery::Natural(java_prepare_natural_order_receiver(Some(
                &key_header(key),
            ))?)
        };
        let compare = |stored: &Option<K>| match &query {
            JavaCheckedTreeMapQuery::Comparator(comparator) => comparator
                .compare_result(key.clone(), stored.clone())
                .map(|result| result.cmp(&0)),
            JavaCheckedTreeMapQuery::Natural(receiver) => {
                let stored = stored.as_ref().map(key_header);
                java_natural_order_compare(receiver, stored.as_ref())
            }
        };

        if root.is_none() && inserting {
            compare(key)?;
        }
        self.traverse(root, compare)
    }

    fn traverse(
        &self,
        mut current: Option<usize>,
        mut compare: impl FnMut(&Option<K>) -> Result<std::cmp::Ordering, JavaException>,
    ) -> Result<JavaCheckedTreeMapPosition, JavaException> {
        let mut parent = None;
        let mut left = false;
        while let Some(node) = current {
            let stored = self.state.borrow().entry(node).0.clone();
            left = match compare(&stored)? {
                std::cmp::Ordering::Equal => return Ok(JavaCheckedTreeMapPosition::Present(node)),
                std::cmp::Ordering::Less => true,
                std::cmp::Ordering::Greater => false,
            };
            parent = current;
            current = self.state.borrow().tree.child(node, left);
        }
        Ok(JavaCheckedTreeMapPosition::Vacant { parent, left })
    }

    pub fn contains_key_result(&self, key: &Option<K>) -> Result<bool, JavaException> {
        let _operation = self.operation();
        Ok(matches!(
            self.locate(key, false)?,
            JavaCheckedTreeMapPosition::Present(_)
        ))
    }

    pub fn put_result(&self, key: Option<K>, value: V) -> Result<Option<V>, JavaException> {
        let _operation = self.operation();
        let position = self.locate(&key, true)?;
        let mut state = self.state.borrow_mut();
        match position {
            JavaCheckedTreeMapPosition::Present(node) => {
                Ok(Some(std::mem::replace(&mut state.entry_mut(node).1, value)))
            }
            JavaCheckedTreeMapPosition::Vacant { parent, left } => {
                let added = state.allocate((key, value));
                // The original empty-map choice survives the first callback.
                // If that callback populated the map, the new root replaces it.
                state.reentered_structure |=
                    state.active_operations > 1 || (parent.is_none() && state.tree.root.is_some());
                if let Some(parent) = parent {
                    if state.reentered_structure {
                        state
                            .tree
                            .insert_after_tree_map_reentry(added, parent, left)?;
                    } else {
                        state.tree.insert(added, Some(parent), left);
                    }
                    state.size = state.size.wrapping_add(1);
                } else {
                    state.tree.insert(added, None, false);
                    state.size = 1;
                }
                state.structural_mod_count = state.structural_mod_count.wrapping_add(1);
                Ok(None)
            }
        }
    }
}

impl<K: Clone, V: Clone> JavaCheckedTreeMap<K, V> {
    pub fn get_result(&self, key: &Option<K>) -> Result<Option<V>, JavaException> {
        let _operation = self.operation();
        Ok(match self.locate(key, false)? {
            JavaCheckedTreeMapPosition::Present(node) => {
                Some(self.state.borrow().entry(node).1.clone())
            }
            JavaCheckedTreeMapPosition::Vacant { .. } => None,
        })
    }

    pub fn remove_result(&self, key: &Option<K>) -> Result<Option<V>, JavaException> {
        let _operation = self.operation();
        let JavaCheckedTreeMapPosition::Present(node) = self.locate(key, false)? else {
            return Ok(None);
        };
        let removed = self.state.borrow_mut().delete_entry(node)?;
        Ok(Some(removed))
    }

    pub fn remove_snapshot_key_result(&self, key: &Option<JavaErasedValue>) -> Result<Option<V>, JavaException>
    where K: 'static {
        let key = key.as_ref().map(|header| {
            let witness = header.source_interface_projection::<JavaCheckedTreeSnapshotKey<K>>()
                .expect("checked TreeMap removal lacks its retained snapshot key witness");
            let state = self.state.borrow();
            let table = state.collection_identities[0].get()
                .expect("checked TreeMap removal lacks its key view identity");
            assert!(std::rc::Weak::ptr_eq(&witness.table, &std::rc::Rc::downgrade(table)),
                "checked TreeMap removal requires a snapshot key from this table");
            witness.key
        });
        self.remove_result(&key)
    }

    pub fn entries_snapshot(&self) -> Vec<(Option<K>, V)> {
        self.state.borrow().entries_snapshot()
    }

    /// The stock SortedMap constructor shares references but builds a new
    /// tree directly from sorted entries, without comparing any keys.
    pub fn sorted_copy(&self) -> Self {
        let state = self.state.borrow();
        let entries = state.entries_snapshot();
        Self::from_state(JavaCheckedTreeMapState {
            comparator: state.comparator.clone(),
            key_header: state.key_header,
            tree: java_checked_tree_map_build_sorted(entries.len()),
            size: entries.len() as i32,
            entries: entries.into_iter().map(Some).collect(),
            free: Vec::new(),
            retired: Default::default(),
            cursor_pins: Default::default(),
            active_operations: 0,
            reentered_structure: false,
            structural_mod_count: 0,
            collection_identities: Default::default(),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum JavaCheckedTreeMapDirection {
    Ascending,
    Descending,
}

impl JavaCheckedTreeMapDirection {
    fn toward_first(self) -> bool {
        self == Self::Ascending
    }
}

impl JavaCheckedMapTree {
    fn tree_map_extreme(&self, mut node: usize, left: bool) -> usize {
        while let Some(child) = self.child(node, left) {
            node = child;
        }
        node
    }

    fn tree_map_step(
        &self,
        mut node: usize,
        direction: JavaCheckedTreeMapDirection,
    ) -> Option<usize> {
        let first = direction.toward_first();
        if let Some(next_branch) = self.child(node, !first) {
            return Some(self.tree_map_extreme(next_branch, first));
        }
        let mut parent = self.links(node).parent;
        while let Some(candidate) = parent {
            if self.child(candidate, !first) != Some(node) {
                break;
            }
            node = candidate;
            parent = self.links(candidate).parent;
        }
        parent
    }
}

impl<K: Clone, V: Clone> JavaCheckedTreeMap<K, V> {
    /// Java firstEntry()/lastEntry() snapshot the references, independent of
    /// later Entry payload replacement. Emission should use an immutable entry.
    pub fn first_entry_snapshot(&self) -> Option<(Option<K>, V)> {
        self.entry_snapshot(true)
    }

    pub fn last_entry_snapshot(&self) -> Option<(Option<K>, V)> {
        self.entry_snapshot(false)
    }

    fn entry_snapshot(&self, left: bool) -> Option<(Option<K>, V)> {
        let state = self.state.borrow();
        state
            .tree
            .root
            .map(|root| state.entry(state.tree.tree_map_extreme(root, left)).clone())
    }
}

impl<K: Clone + 'static, V: Clone + 'static> JavaCheckedTreeMap<K, V> {
    pub fn keys_iterator(&self) -> JavaIterator<Option<K>> {
        self.iterator(JavaCheckedTreeMapDirection::Ascending, |entry| {
            entry.0.clone()
        })
    }

    pub fn values_iterator(&self) -> JavaIterator<V> {
        self.iterator(JavaCheckedTreeMapDirection::Ascending, |entry| {
            entry.1.clone()
        })
    }

    pub fn descending_keys_iterator(&self) -> JavaIterator<Option<K>> {
        self.iterator(JavaCheckedTreeMapDirection::Descending, |entry| {
            entry.0.clone()
        })
    }

    fn iterator<T: 'static>(
        &self,
        direction: JavaCheckedTreeMapDirection,
        project: fn(&(Option<K>, V)) -> T,
    ) -> JavaIterator<T> {
        let cursor = std::rc::Rc::new(JavaCheckedTreeMapCursor::new(self.clone(), direction));
        let has_next = cursor.clone();
        let next = cursor.clone();
        JavaIterator::new_live(
            move || Ok(has_next.next.get().is_some()),
            move || next.next_result(project),
            move || cursor.remove_result(),
        )
    }
}

struct JavaCheckedTreeMapCursor<K, V> {
    map: JavaCheckedTreeMap<K, V>,
    next: std::cell::Cell<Option<usize>>,
    last: std::cell::Cell<Option<usize>>,
    expected_mod_count: std::cell::Cell<i32>,
    direction: JavaCheckedTreeMapDirection,
}

impl<K, V> JavaCheckedTreeMapCursor<K, V> {
    fn new(map: JavaCheckedTreeMap<K, V>, direction: JavaCheckedTreeMapDirection) -> Self {
        let (next, expected_mod_count) = {
            let mut state = map.state.borrow_mut();
            let next = state
                .tree
                .root
                .map(|root| state.tree.tree_map_extreme(root, direction.toward_first()));
            state.pin_cursor_entry(next);
            (next, state.structural_mod_count)
        };
        Self {
            map,
            direction,
            next: std::cell::Cell::new(next),
            last: std::cell::Cell::new(None),
            expected_mod_count: std::cell::Cell::new(expected_mod_count),
        }
    }

    fn set_position(
        state: &mut JavaCheckedTreeMapState<K, V>,
        position: &std::cell::Cell<Option<usize>>,
        node: Option<usize>,
    ) {
        if position.get() != node {
            state.pin_cursor_entry(node);
            state.unpin_cursor_entry(position.replace(node));
        }
    }

    fn check_revision(&self, state: &JavaCheckedTreeMapState<K, V>) -> Result<(), JavaException> {
        if self.expected_mod_count.get() == state.structural_mod_count {
            Ok(())
        } else {
            Err(tree_map_cursor_error("ConcurrentModificationException"))
        }
    }

    fn next_result<T>(&self, project: impl FnOnce(&(Option<K>, V)) -> T) -> Result<T, JavaException> {
        let node = self
            .next
            .get()
            .ok_or_else(|| tree_map_cursor_error("NoSuchElementException"))?;
        let mut state = self.map.state.borrow_mut();
        self.check_revision(&state)?;
        let next = state.tree.tree_map_step(node, self.direction);
        let result = project(state.entry(node));
        Self::set_position(&mut state, &self.last, Some(node));
        Self::set_position(&mut state, &self.next, next);
        if state.active_operations == 0 {
            state.release_detached();
        }
        Ok(result)
    }
}

impl<K: Clone, V: Clone> JavaCheckedTreeMapCursor<K, V> {
    fn remove_result(&self) -> Result<(), JavaException> {
        let node = self
            .last
            .get()
            .ok_or_else(|| tree_map_cursor_error("IllegalStateException"))?;
        let _operation = self.map.operation();
        let mut state = self.map.state.borrow_mut();
        self.check_revision(&state)?;
        let links = state.tree.links(node);
        if self.direction == JavaCheckedTreeMapDirection::Ascending
            && links.left.is_some()
            && links.right.is_some()
        {
            // Deleting this node copies its successor into it. The cursor
            // yields the successor from the surviving ID on the next step.
            Self::set_position(&mut state, &self.next, Some(node));
        }
        state.delete_entry(node)?;
        Self::set_position(&mut state, &self.last, None);
        self.expected_mod_count.set(state.structural_mod_count);
        Ok(())
    }
}

impl<K, V> Drop for JavaCheckedTreeMapCursor<K, V> {
    fn drop(&mut self) {
        let mut state = self.map.state.borrow_mut();
        state.unpin_cursor_entry(self.last.get());
        state.unpin_cursor_entry(self.next.get());
        if state.active_operations == 0 {
            state.release_detached();
        }
    }
}

/// Sequential ValueSpliterator, separate from the eagerly bound Iterator.
/// Retaining the next entry keeps it alive during a reentrant callback.
struct JavaCheckedTreeValueCursor<K, V> {
    map: JavaCheckedTreeMap<K, V>,
    next: Option<usize>,
    expected_mod_count: Option<i32>,
}

impl<K, V: Clone> JavaCheckedTreeValueCursor<K, V> {
    fn new(map: JavaCheckedTreeMap<K, V>) -> Self {
        Self { map, next: None, expected_mod_count: None }
    }

    fn try_advance(
        &mut self,
        action: &mut dyn FnMut(V) -> Result<(), JavaException>,
    ) -> Result<bool, JavaException> {
        let (value, expected_mod_count) = {
            let mut state = self.map.state.borrow_mut();
            let expected = *self.expected_mod_count.get_or_insert_with(|| {
                self.next = state.tree.root.map(|root| state.tree.tree_map_extreme(root, true));
                state.pin_cursor_entry(self.next);
                state.structural_mod_count
            });
            let Some(current) = self.next else { return Ok(false); };
            let value = state.entry(current).1.clone();
            self.next = state.tree.tree_map_step(current, JavaCheckedTreeMapDirection::Ascending);
            state.pin_cursor_entry(self.next);
            state.unpin_cursor_entry(Some(current));
            if state.active_operations == 0 {
                state.release_detached();
            }
            (value, expected)
        };
        action(value)?;
        if self.map.state.borrow().structural_mod_count != expected_mod_count {
            return Err(tree_map_cursor_error("ConcurrentModificationException"));
        }
        Ok(true)
    }
}

impl<K, V> Drop for JavaCheckedTreeValueCursor<K, V> {
    fn drop(&mut self) {
        let mut state = self.map.state.borrow_mut();
        state.unpin_cursor_entry(self.next);
        if state.active_operations == 0 {
            state.release_detached();
        }
    }
}

fn tree_map_cursor_error(name: &'static str) -> JavaException {
    JavaException::from_constructor(name, None, None)
}

// Keep detached Java entries alive through recursive lookups. A cursor can
// extend a specific Entry's lifetime beyond the outermost operation.
struct JavaCheckedTreeMapOperation<'a, K, V>(&'a std::cell::RefCell<JavaCheckedTreeMapState<K, V>>);

impl<K, V> Drop for JavaCheckedTreeMapOperation<'_, K, V> {
    fn drop(&mut self) {
        let mut state = self.0.borrow_mut();
        state.active_operations -= 1;
        if state.active_operations == 0 {
            state.release_detached();
        }
    }
}

impl<K, V> JavaCheckedTreeMapState<K, V> {
    fn entry(&self, node: usize) -> &(Option<K>, V) {
        self.entries[node]
            .as_ref()
            .expect("retained checked TreeMap entry")
    }

    fn entry_mut(&mut self, node: usize) -> &mut (Option<K>, V) {
        self.entries[node]
            .as_mut()
            .expect("retained checked TreeMap entry")
    }

    fn allocate(&mut self, entry: (Option<K>, V)) -> usize {
        if let Some(node) = self.free.pop() {
            self.entries[node] = Some(entry);
            node
        } else {
            let node = self.entries.len();
            self.entries.push(Some(entry));
            node
        }
    }

    fn pin_cursor_entry(&mut self, node: Option<usize>) {
        if let Some(node) = node {
            *self.cursor_pins.entry(node).or_default() += 1;
        }
    }

    fn unpin_cursor_entry(&mut self, node: Option<usize>) {
        if let Some(node) = node {
            let count = self
                .cursor_pins
                .get_mut(&node)
                .expect("owned TreeMap cursor entry pin");
            *count -= 1;
            if *count == 0 {
                self.cursor_pins.remove(&node);
            }
        }
    }

    fn release_detached(&mut self) {
        if std::mem::take(&mut self.reentered_structure) {
            let reachable = self.reachable_entries(self.tree.root, false);
            self.retired = self
                .tree
                .nodes
                .keys()
                .copied()
                .filter(|node| !reachable.contains(node))
                .collect();
        }
        if self.retired.is_empty() {
            return;
        }
        // A pin in a reentrantly detached component retains its Java links.
        // Ordinary deletion clears the retired node's links, so the common
        // path visits at most the retired entries referenced by cursors.
        let pinned = self
            .cursor_pins
            .keys()
            .copied()
            .filter(|node| self.retired.contains(node));
        let protected = self.reachable_entries(pinned, true);
        self.retired.retain(|node| {
            if protected.contains(node) {
                return true;
            }
            self.tree.nodes.remove(node);
            if self.entries[*node].take().is_some() {
                self.free.push(*node);
            }
            false
        });
    }

    fn reachable_entries(
        &self,
        roots: impl IntoIterator<Item = usize>,
        include_parent: bool,
    ) -> std::collections::HashSet<usize> {
        let mut visited = std::collections::HashSet::new();
        let mut pending = roots.into_iter().collect::<Vec<_>>();
        while let Some(node) = pending.pop() {
            if visited.insert(node) {
                let links = self.tree.links(node);
                pending.extend(links.left);
                pending.extend(links.right);
                if include_parent {
                    pending.extend(links.parent);
                }
            }
        }
        visited
    }
}

impl<K: Clone, V: Clone> JavaCheckedTreeMapState<K, V> {
    fn delete_entry(&mut self, node: usize) -> Result<V, JavaException> {
        let old_value = self.entry(node).1.clone();
        self.structural_mod_count = self.structural_mod_count.wrapping_add(1);
        self.size = self.size.wrapping_sub(1);
        self.reentered_structure |= self.active_operations > 1;

        let links = self.tree.links(node);
        // Unlike a HashMap tree bin, TreeMap retains the target Entry and
        // changes its two payload references before deleting the successor.
        let removed = match (links.left, links.right) {
            (Some(_), Some(mut successor)) => {
                while let Some(next) = self.tree.child(successor, true) {
                    successor = next;
                }
                *self.entry_mut(node) = self.entry(successor).clone();
                successor
            }
            _ => node,
        };
        let old = self.tree.links(removed);
        if old.parent.is_none() && self.tree.root != Some(removed) {
            // A reentrant delete may already have detached this exact Entry.
            // The JDK still uses the saved object and updates its size/root.
            self.reentered_structure = true;
        }
        // Use the shared nil-hole deletion only after isolating an Entry
        // with at most one child, avoiding its different successor move.
        let result = if self.reentered_structure {
            self.tree.delete_after_tree_map_reentry(removed)
        } else {
            self.tree.remove_node(removed);
            self.tree.nodes.insert(
                removed,
                JavaCheckedMapTreeLinks {
                    red: old.red,
                    ..Default::default()
                },
            );
            Ok(())
        };
        self.retired.insert(removed);
        result.map(|()| old_value)
    }

    fn entries_snapshot(&self) -> Vec<(Option<K>, V)> {
        self.snapshot_by(Clone::clone)
    }

    fn snapshot_by<T>(&self, copy: fn(&(Option<K>, V)) -> T) -> Vec<T> {
        let mut ordered = Vec::with_capacity(self.size.max(0) as usize);
        let mut parents = Vec::new();
        let mut current = self.tree.root;
        loop {
            while let Some(node) = current {
                parents.push(node);
                current = self.tree.child(node, true);
            }
            let Some(node) = parents.pop() else {
                break;
            };
            ordered.push(copy(self.entry(node)));
            current = self.tree.child(node, false);
        }
        ordered
    }
}

// The shared red-black engine operates on an attached tree. A recursive
// Java callback can detach the entry selected by the outer operation. In
// that case mirror TreeMap's nullable link operations and root writes.
impl JavaCheckedMapTree {
    fn tree_map_parent(&self, node: Option<usize>) -> Option<usize> {
        node.and_then(|node| self.links(node).parent)
    }

    fn tree_map_child(&self, node: Option<usize>, left: bool) -> Option<usize> {
        node.and_then(|node| self.child(node, left))
    }

    fn tree_map_set_red(&mut self, node: Option<usize>, red: bool) {
        if let Some(node) = node {
            self.edit(node).red = red;
        }
    }

    fn tree_map_rotate(&mut self, pivot: Option<usize>, left: bool) -> Result<(), JavaException> {
        if let Some(pivot) = pivot {
            self.child(pivot, !left).ok_or_else(tree_map_null_link)?;
            self.rotate(pivot, left);
        }
        Ok(())
    }

    fn insert_after_tree_map_reentry(
        &mut self,
        added: usize,
        parent: usize,
        left: bool,
    ) -> Result<(), JavaException> {
        self.nodes.insert(
            added,
            JavaCheckedMapTreeLinks {
                parent: Some(parent),
                red: true,
                ..Default::default()
            },
        );
        self.set_child(parent, left, Some(added));
        let mut current = Some(added);
        while current.is_some() && current != self.root {
            let parent = self
                .tree_map_parent(current)
                .ok_or_else(tree_map_null_link)?;
            if !self.is_red(Some(parent)) {
                break;
            }
            let grandparent = self.tree_map_parent(Some(parent));
            let parent_is_left = self.tree_map_child(grandparent, true) == Some(parent);
            let uncle = self.tree_map_child(grandparent, !parent_is_left);
            if self.is_red(uncle) {
                self.tree_map_set_red(Some(parent), false);
                self.tree_map_set_red(uncle, false);
                self.tree_map_set_red(grandparent, true);
                current = grandparent;
            } else {
                if current == self.child(parent, !parent_is_left) {
                    current = Some(parent);
                    self.tree_map_rotate(current, parent_is_left)?;
                }
                let parent = self.tree_map_parent(current);
                let grandparent = self.tree_map_parent(parent);
                self.tree_map_set_red(parent, false);
                self.tree_map_set_red(grandparent, true);
                self.tree_map_rotate(grandparent, !parent_is_left)?;
            }
        }
        let root = self.root.ok_or_else(tree_map_null_link)?;
        self.edit(root).red = false;
        Ok(())
    }

    fn delete_after_tree_map_reentry(&mut self, removed: usize) -> Result<(), JavaException> {
        let old = self.links(removed);
        if let Some(replacement) = old.left.or(old.right) {
            self.transplant(removed, Some(replacement));
            *self.edit(removed) = JavaCheckedMapTreeLinks {
                red: old.red,
                ..Default::default()
            };
            if !old.red {
                self.fix_tree_map_after_reentry(Some(replacement))?;
            }
        } else if old.parent.is_none() {
            self.root = None;
        } else {
            if !old.red {
                self.fix_tree_map_after_reentry(Some(removed))?;
            }
            if let Some(parent) = self.links(removed).parent {
                for left in [true, false] {
                    if self.child(parent, left) == Some(removed) {
                        self.set_child(parent, left, None);
                        break;
                    }
                }
                self.edit(removed).parent = None;
            }
        }
        Ok(())
    }

    fn fix_tree_map_after_reentry(&mut self, mut node: Option<usize>) -> Result<(), JavaException> {
        while node != self.root && !self.is_red(node) {
            let parent = self.tree_map_parent(node);
            let left = self.tree_map_child(parent, true) == node;
            let mut sibling = self.tree_map_child(parent, !left);
            if self.is_red(sibling) {
                self.tree_map_set_red(sibling, false);
                self.tree_map_set_red(parent, true);
                self.tree_map_rotate(parent, left)?;
                sibling = self.tree_map_child(self.tree_map_parent(node), !left);
            }
            let near = self.tree_map_child(sibling, left);
            let far = self.tree_map_child(sibling, !left);
            if !self.is_red(near) && !self.is_red(far) {
                self.tree_map_set_red(sibling, true);
                node = self.tree_map_parent(node);
                continue;
            }
            if !self.is_red(far) {
                self.tree_map_set_red(near, false);
                self.tree_map_set_red(sibling, true);
                self.tree_map_rotate(sibling, !left)?;
                sibling = self.tree_map_child(self.tree_map_parent(node), !left);
            }
            let parent = self.tree_map_parent(node);
            let far = self.tree_map_child(sibling, !left);
            self.tree_map_set_red(sibling, self.is_red(parent));
            self.tree_map_set_red(parent, false);
            self.tree_map_set_red(far, false);
            self.tree_map_rotate(parent, left)?;
            node = self.root;
        }
        self.tree_map_set_red(node, false);
        Ok(())
    }
}

fn tree_map_null_link() -> JavaException {
    JavaException::from_constructor("NullPointerException", None, None)
}

fn java_checked_tree_map_build_sorted(len: usize) -> JavaCheckedMapTree {
    // floor(log2(len + 1)), computed without an overflowing addition.
    let mut red_level = 0;
    let mut remaining = len;
    while remaining > 0 {
        red_level += 1;
        remaining = (remaining - 1) / 2;
    }

    fn build(
        tree: &mut JavaCheckedMapTree,
        start: usize,
        end: usize,
        depth: usize,
        red_level: usize,
        parent: Option<usize>,
    ) -> Option<usize> {
        if start == end {
            return None;
        }
        let middle = start + (end - start - 1) / 2;
        let left = build(tree, start, middle, depth + 1, red_level, Some(middle));
        let right = build(tree, middle + 1, end, depth + 1, red_level, Some(middle));
        tree.nodes.insert(
            middle,
            JavaCheckedMapTreeLinks {
                parent,
                left,
                right,
                red: depth == red_level,
            },
        );
        Some(middle)
    }

    let mut tree = JavaCheckedMapTree::default();
    tree.root = build(&mut tree, 0, len, 0, red_level, None);
    tree
}
