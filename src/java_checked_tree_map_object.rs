/// A positive, executable Map view. In particular these queries keep the
/// incoming Object key and can dispatch the target map's own comparator.
pub trait JavaCheckedMapObjectQuery {
    fn identity(&self) -> *const ();
    fn size_result(&self) -> Result<i32, JavaException>;
    fn equals_result(&self, other: &dyn JavaCheckedMapObjectQuery) -> Result<bool, JavaException>;
    fn hash_code_result(&self) -> Result<i32, JavaException>;
    fn to_string_result(&self) -> Result<JavaLogicalString, JavaException>;
    fn get_object_result(
        &self,
        key: Option<&JavaErasedValue>,
    ) -> Result<Option<JavaErasedValue>, JavaException>;
    fn contains_object_key_result(
        &self,
        key: Option<&JavaErasedValue>,
    ) -> Result<bool, JavaException>;
}

type JavaTreeObjectComparator =
    dyn Fn(Option<&JavaErasedValue>, Option<&JavaErasedValue>) -> Result<i32, JavaException>;

struct JavaCheckedTreeObjectView<K, V> {
    original: JavaCheckedTreeMap<K, V>,
    value_header: fn(&V) -> Option<JavaErasedValue>,
}

impl<K: Clone, V: Clone> JavaCheckedMapObjectQuery for JavaCheckedTreeObjectView<K, V> {
    fn identity(&self) -> *const () {
        self.original.java_reference_identity()
    }

    fn size_result(&self) -> Result<i32, JavaException> {
        Ok(self.original.len())
    }

    fn equals_result(&self, other: &dyn JavaCheckedMapObjectQuery) -> Result<bool, JavaException> {
        self.original
            .object_map_equals_result(other, self.value_header)
    }

    fn hash_code_result(&self) -> Result<i32, JavaException> {
        self.original.object_map_hash_code_result(self.value_header)
    }

    fn to_string_result(&self) -> Result<JavaLogicalString, JavaException> {
        self.original.object_map_to_string_result(self.value_header)
    }

    fn get_object_result(
        &self,
        key: Option<&JavaErasedValue>,
    ) -> Result<Option<JavaErasedValue>, JavaException> {
        Ok(self
            .original
            .get_original_key_result(key)?
            .as_ref()
            .and_then(self.value_header))
    }

    fn contains_object_key_result(
        &self,
        key: Option<&JavaErasedValue>,
    ) -> Result<bool, JavaException> {
        self.original.contains_original_key_result(key)
    }
}

impl<K: Clone + 'static, V: Clone + 'static> JavaCheckedTreeMap<K, V> {
    pub(crate) fn retained_object_view(
        &self,
        value_header: fn(&V) -> Option<JavaErasedValue>,
    ) -> std::rc::Rc<dyn JavaCheckedMapObjectQuery> {
        std::rc::Rc::new(JavaCheckedTreeObjectView {
            original: self.clone(),
            value_header,
        })
    }
}

impl<K: 'static, V: Clone + 'static> JavaCheckedTreeMap<K, V> {
    pub(crate) fn erased_object_hash_header(
        &self,
        value_header: fn(&V) -> Option<JavaErasedValue>,
    ) -> JavaErasedValue {
        let original = self.clone();
        JavaErasedValue::from_unprojected_source_reference(self.clone())
            .with_java_runtime_class(JavaClass::<()>::literal("java.util.TreeMap"))
            .with_java_canonical_object_hash_projection(move || {
                let original = original.clone();
                Box::new(JavaCanonicalObjectHashOperation::from_fn(move || {
                    original.object_map_hash_code_result(value_header)
                }))
            })
    }
}

impl<K: Clone, V> JavaCheckedTreeMap<K, V> {
    fn erased_comparator(&self) -> Option<JavaErasedTreeComparator> {
        self.comparator().map(|source| {
            source
                .java_comparator_projection::<JavaErasedTreeComparator>()
                .cloned()
                .expect("checked TreeMap Object lookup requires the original comparator operation")
        })
    }

    pub(crate) fn contains_original_key_result(
        &self,
        key: Option<&JavaErasedValue>,
    ) -> Result<bool, JavaException> {
        let _operation = self.operation();
        let comparator = self.erased_comparator();
        Ok(matches!(
            self.locate_original_key(key, comparator.as_deref())?,
            JavaCheckedTreeMapPosition::Present(_)
        ))
    }

    fn locate_original_key(
        &self,
        key: Option<&JavaErasedValue>,
        comparator: Option<&JavaTreeObjectComparator>,
    ) -> Result<JavaCheckedTreeMapPosition, JavaException> {
        let (root, key_header) = {
            let state = self.state.borrow();
            (state.tree.root, state.key_header)
        };
        if let Some(compare) = comparator {
            return self.traverse(root, |stored| {
                let stored = stored.as_ref().map(key_header);
                compare(key, stored.as_ref()).map(|result| result.cmp(&0))
            });
        }
        let key =
            key.ok_or_else(|| JavaException::from_constructor("NullPointerException", None, None))?;
        let receiver = java_prepare_natural_order_receiver(Some(key))?;
        self.traverse(root, |stored| {
            let stored = stored.as_ref().map(key_header);
            java_natural_order_compare(&receiver, stored.as_ref())
        })
    }
}

impl<K: Clone, V: Clone> JavaCheckedTreeMap<K, V> {
    pub(crate) fn get_original_key_result(
        &self,
        key: Option<&JavaErasedValue>,
    ) -> Result<Option<V>, JavaException> {
        let _operation = self.operation();
        let comparator = self.erased_comparator();
        let result = match self.locate_original_key(key, comparator.as_deref())? {
            JavaCheckedTreeMapPosition::Present(node) => {
                Some(self.state.borrow().entry(node).1.clone())
            }
            JavaCheckedTreeMapPosition::Vacant { .. } => None,
        };
        Ok(result)
    }

    pub(crate) fn remove_original_key_result(
        &self,
        key: Option<&JavaErasedValue>,
    ) -> Result<Option<V>, JavaException> {
        let _operation = self.operation();
        let comparator = self.erased_comparator();
        let JavaCheckedTreeMapPosition::Present(node) =
            self.locate_original_key(key, comparator.as_deref())?
        else {
            return Ok(None);
        };
        let value = self.state.borrow_mut().delete_entry(node)?;
        Ok(Some(value))
    }
}

impl<K: Clone, V: Clone> JavaCheckedTreeMap<K, V> {
    pub fn object_map_equals_result(
        &self,
        other: &dyn JavaCheckedMapObjectQuery,
        value_header: impl Fn(&V) -> Option<JavaErasedValue>,
    ) -> Result<bool, JavaException> {
        if self.java_reference_identity() == other.identity() {
            return Ok(true);
        }
        if other.size_result()? != self.len() {
            return Ok(false);
        }

        let compare = || -> Result<bool, JavaException> {
            let key_header = self.state.borrow().key_header;
            let cursor =
                JavaCheckedTreeMapCursor::new(self.clone(), JavaCheckedTreeMapDirection::Ascending);
            while cursor.next.get().is_some() {
                let (key, value) = cursor.next_result(std::clone::Clone::clone)?;
                let key = key.as_ref().map(key_header);
                let value = value_header(&value);
                let peer = other.get_object_result(key.as_ref())?;
                let matches = if let Some(value) = value.as_ref() {
                    java_erased_direct_reference_equals_result(Some(value), peer.as_ref())?
                } else {
                    peer.is_none() && other.contains_object_key_result(key.as_ref())?
                };
                if !matches {
                    return Ok(false);
                }
            }
            Ok(true)
        };

        match compare() {
            Err(error)
                if error.is_instance(&[
                    "java.lang.ClassCastException",
                    "java.lang.NullPointerException",
                ]) =>
            {
                Ok(false)
            }
            result => result,
        }
    }
}

impl<K, V: Clone> JavaCheckedTreeMap<K, V> {
    pub fn object_map_hash_code_result(
        &self,
        value_header: impl Fn(&V) -> Option<JavaErasedValue>,
    ) -> Result<i32, JavaException> {
        let key_header = self.state.borrow().key_header;
        let cursor =
            JavaCheckedTreeMapCursor::new(self.clone(), JavaCheckedTreeMapDirection::Ascending);
        let mut sum = 0i32;
        while cursor.next.get().is_some() {
            let key = cursor.next_result(|entry| entry.0.as_ref().map(key_header))?;
            let key_hash = java_optional_map_object_hash(key)?;
            // TreeMap.Entry reads its value after the key's hash callback.
            // The cursor pins this exact Entry through structural reentry.
            let entry = cursor
                .last
                .get()
                .expect("a yielded TreeMap Entry is pinned");
            let value = self.state.borrow().entry(entry).1.clone();
            let value_hash = java_optional_map_object_hash(value_header(&value))?;
            sum = sum.wrapping_add(key_hash ^ value_hash);
        }
        Ok(sum)
    }

    pub fn object_map_to_string_result(
        &self,
        value_header: impl Fn(&V) -> Option<JavaErasedValue>,
    ) -> Result<JavaLogicalString, JavaException> {
        let identity = self.java_reference_identity();
        let key_header = self.state.borrow().key_header;
        let cursor =
            JavaCheckedTreeMapCursor::new(self.clone(), JavaCheckedTreeMapDirection::Ascending);
        let mut parts = vec!["{".to_string().into()];
        while cursor.next.get().is_some() {
            // AbstractMap.toString reads both references before invoking
            // either toString. Later replacement does not retarget this value.
            let (key, value) =
                cursor.next_result(|(key, value)| (key.as_ref().map(key_header), value.clone()))?;
            let value = value_header(&value);
            parts.push(java_map_object_entry_text(key.as_ref(), identity)?);
            parts.push("=".to_string().into());
            parts.push(java_map_object_entry_text(value.as_ref(), identity)?);
            if cursor.next.get().is_some() {
                parts.push(", ".to_string().into());
            }
        }
        parts.push("}".to_string().into());
        Ok(java_erased_text_join(&parts, ""))
    }
}

fn java_optional_map_object_hash(header: Option<JavaErasedValue>) -> Result<i32, JavaException> {
    header
        .as_ref()
        .map_or(Ok(0), |value| java_erased_any_hash_code_result(value))
}

fn java_map_object_entry_text(
    header: Option<&JavaErasedValue>,
    map_identity: *const (),
) -> Result<JavaLogicalString, JavaException> {
    let Some(header) = header else {
        return Ok("null".to_string().into());
    };
    if header.java_reference_identity() == map_identity {
        return Ok("(this Map)".to_string().into());
    }
    java_erased_any_to_string_result(header)
}
