/// Build the private TreeSet backing an immediately projected iterator.
/// The map remains live while TreeSet runs the original key comparisons.
pub fn java_checked_map_sorted_key_iterator<K: Clone, V>(
    source: &JavaCheckedHashMap<Option<K>, V>,
) -> Result<JavaIterator<K>, JavaException> {
    let mut tree = JavaCheckedMapTree::default();
    let mut entries: Vec<(Option<K>, Option<JavaErasedValue>)> = Vec::new();
    'keys: for entry in source.tree_set_key_results() {
        let (key, header) = entry?;
        let compare = java_prepare_natural_order_receiver(header.as_ref())?;
        let mut current = tree.root;
        let mut parent = None;
        let mut left = false;
        if current.is_none() {
            // TreeMap validates the first key through a real self-comparison.
            java_natural_order_compare(&compare, header.as_ref())?;
        }
        while let Some(node) = current {
            left = match java_natural_order_compare(&compare, entries[node].1.as_ref())? {
                std::cmp::Ordering::Less => true,
                std::cmp::Ordering::Equal => continue 'keys,
                std::cmp::Ordering::Greater => false,
            };
            parent = current;
            current = tree.child(node, left);
        }
        let added = entries.len();
        entries.push((key, header));
        tree.insert(added, parent, left);
    }

    let mut ordered = Vec::with_capacity(entries.len());
    let mut parents = Vec::new();
    let mut current = tree.root;
    loop {
        while let Some(node) = current {
            parents.push(node);
            current = tree.child(node, true);
        }
        let Some(node) = parents.pop() else { break; };
        ordered.push(entries[node].0.take().expect("unvisited TreeSet key"));
        current = tree.child(node, false);
    }
    // The iterator owns the only projection of this tree. Its successful
    // next already moved the key out, and remove settles that index.
    Ok(JavaIterator::new_with_remove(ordered, |_| Ok(JavaIteratorRemoveStatus::Applied)))
}
