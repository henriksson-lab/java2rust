#[derive(Clone, Copy)]
struct BitSetStreamBounds {
    index: i32,
    fence: i32,
    estimated_size: i64,
}

impl BitSetStreamBounds {
    fn bind(owner: &BitSet, bounds: &std::cell::RefCell<Option<Self>>) -> Self {
        let mut bounds = bounds.borrow_mut();
        *bounds.get_or_insert_with(|| {
            let words = owner.words.borrow();
            Self {
                index: words.next(0, true).expect("non-negative index"),
                fence: words.stream_fence(),
                estimated_size: i64::from(words.cardinality()),
            }
        })
    }

    fn next_within_fence(&self, owner: &BitSet) -> Option<i32> {
        if self.index < 0
            || self.index > self.fence
            || (self.index == self.fence && self.fence != i32::MAX)
        {
            return None;
        }
        let next = self.index.checked_add(1).map_or(-1, |first| {
            owner
                .words
                .borrow()
                .next(first, true)
                .expect("non-negative index")
        });
        Some(next)
    }
}

impl BitSet {
    pub fn stream(&self) -> JavaStream<i32> {
        JavaStream::from_owned_traversal(self.stream_traversal())
    }

    fn stream_traversal(&self) -> JavaLocalStreamTraversal<i32> {
        let state = std::rc::Rc::new(std::cell::RefCell::new(None));
        let size_owner = self.clone();
        let size_state = std::rc::Rc::clone(&state);
        let advance_owner = self.clone();
        let advance_state = std::rc::Rc::clone(&state);
        let bulk_owner = self.clone();
        let bulk_state = state;
        // JDK BitSet's root spliterator is ORDERED, DISTINCT, SORTED and
        // SIZED. The fence and initial estimate bind at first consumption.
        JavaLocalStreamTraversal::from_operations(
            0x55,
            move || {
                Ok(Some(
                    BitSetStreamBounds::bind(&size_owner, &size_state).estimated_size,
                ))
            },
            move |sink| {
                let mut bounds = BitSetStreamBounds::bind(&advance_owner, &advance_state);
                let Some(next) = bounds.next_within_fence(&advance_owner) else {
                    return Ok(false);
                };
                let current = bounds.index;
                bounds.index = next;
                *advance_state.borrow_mut() = Some(bounds);
                sink.accept_result(current)?;
                Ok(true)
            },
            move |sink| {
                let mut bounds = BitSetStreamBounds::bind(&bulk_owner, &bulk_state);
                *bulk_state.borrow_mut() = Some(BitSetStreamBounds {
                    index: -1,
                    ..bounds
                });
                while let Some(next) = bounds.next_within_fence(&bulk_owner) {
                    let current = bounds.index;
                    bounds.index = next;
                    sink.accept_result(current)?;
                }
                Ok(())
            },
        )
    }
}
