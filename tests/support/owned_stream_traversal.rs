mod owned_stream_foundation_probe {
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
        sync::{Arc, Mutex},
    };
    type View = JavaLocalSpliterator<i32, Consumer<i32>, Comparator<i32>>;
    #[derive(Clone)]
    struct Source(Rc<State>);
    struct State {
        position: Cell<i32>,
        end: i32,
        flags: i32,
        trace: RefCell<String>,
        saved: RefCell<Option<Consumer<i32>>>,
    }
    impl Source {
        fn new(end: i32, flags: i32) -> Self {
            Self(Rc::new(State {
                position: Cell::new(0),
                end,
                flags,
                trace: RefCell::new(String::new()),
                saved: RefCell::new(None),
            }))
        }
        fn event(&self, ch: char) {
            self.0.trace.borrow_mut().push(ch);
        }
        fn take_trace(&self) -> String {
            std::mem::take(&mut *self.0.trace.borrow_mut())
        }
        fn fire(&self, value: i32) {
            let action = self.0.saved.borrow().as_ref().unwrap().clone();
            action.accept_result(value).unwrap();
        }
    }
    impl JavaReferenceIdentity for Source {
        fn java_reference_identity(&self) -> *const () {
            Rc::as_ptr(&self.0).cast()
        }
    }
    impl JavaSpliteratorAccess<i32, View, Consumer<i32>, Comparator<i32>> for Source {
        fn try_advance_result(&self, action: Option<Consumer<i32>>) -> Result<bool, JavaException> {
            self.event('A');
            let action = action
                .ok_or_else(|| JavaException::new("NullPointerException", "action".to_string()))?;
            *self.0.saved.borrow_mut() = Some(action.clone());
            let p = self.0.position.get();
            if p == self.0.end {
                return Ok(false);
            }
            self.0.position.set(p + 1);
            action.accept_result(p)?;
            Ok(true)
        }
        fn for_each_remaining_result(
            &self,
            action: Option<Consumer<i32>>,
        ) -> Result<(), JavaException> {
            self.event('B');
            let action = action
                .ok_or_else(|| JavaException::new("NullPointerException", "action".to_string()))?;
            *self.0.saved.borrow_mut() = Some(action.clone());
            let start = self.0.position.replace(self.0.end);
            for value in start..self.0.end {
                action.accept_result(value)?;
            }
            Ok(())
        }
        fn try_split_result(&self) -> Result<Option<View>, JavaException> {
            Ok(None)
        }
        fn estimate_size_result(&self) -> Result<i64, JavaException> {
            self.event('E');
            Ok((self.0.end - self.0.position.get()) as i64)
        }
        fn characteristics_result(&self) -> Result<i32, JavaException> {
            self.event('C');
            Ok(self.0.flags)
        }
        fn get_comparator_result(&self) -> Result<Option<Comparator<i32>>, JavaException> {
            self.event('G');
            if self.0.flags & 4 == 0 {
                return Err(JavaException::new("IllegalStateException", String::new()));
            }
            Ok(None)
        }
        fn original_reference(&self) -> Box<dyn std::any::Any> {
            Box::new(self.clone())
        }
    }
    fn traversal(source: &Source) -> JavaLocalStreamTraversal<i32> {
        let view = View::from_provider(source.clone());
        let flags = view.characteristics_result().unwrap();
        if flags & 4 != 0 {
            view.get_comparator_result().unwrap();
        }
        let size = view.clone();
        let advance = view.clone();
        let bulk = view;
        JavaLocalStreamTraversal::from_operations(
            flags,
            move || {
                size.exact_size_if_known_result()
                    .map(|value| (value >= 0).then_some(value))
            },
            move |sink| {
                let identity = sink.java_reference_identity();
                advance.try_advance_result(Some(
                    Consumer::from_shared_fallible_fn(move |v| sink.accept_result(v))
                        .with_java_reference_identity(identity),
                ))
            },
            move |sink| {
                let identity = sink.java_reference_identity();
                bulk.for_each_remaining_result(Some(
                    Consumer::from_shared_fallible_fn(move |v| sink.accept_result(v))
                        .with_java_reference_identity(identity),
                ))
            },
        )
    }
    fn row(label: &str, value: impl std::fmt::Display, source: &Source) -> String {
        format!("{label}={value}:{}", source.take_trace())
    }
    pub fn lifecycle() -> String {
        let mut rows = Vec::new();
        let source = Source::new(4, 0x4040);
        let stream = traversal(&source);
        rows.push(row("factory", 0, &source));
        source.0.position.set(1);
        let observer = source.clone();
        let stream = stream.map_owned(move |x| {
            observer.event('M');
            Ok(x)
        });
        rows.push(row(
            "count-alias",
            stream.count_owned_result().unwrap(),
            &source,
        ));
        let source = Source::new(4, 0x40);
        let stream = traversal(&source);
        source.take_trace();
        let observer = source.clone();
        let stream = stream.filter_owned(move |x| {
            observer.event('F');
            Ok(x % 2 == 0)
        });
        rows.push(row(
            "filter-count",
            stream.count_owned_result().unwrap(),
            &source,
        ));
        let source = Source::new(4, 0x40);
        let stream = traversal(&source);
        source.take_trace();
        let observer = source.clone();
        let stream = stream.map_owned(move |x| {
            observer.event('M');
            Ok(x)
        });
        let observer = source.clone();
        stream
            .for_each_owned_result(JavaLocalStreamSink::new(move |_| {
                observer.event('X');
                Ok(())
            }))
            .unwrap();
        rows.push(row("map-bulk", source.0.position.get(), &source));
        let source = Source::new(4, 0x40);
        let stream = traversal(&source);
        source.take_trace();
        let stream = stream.limit_owned_result(2).unwrap();
        let observer = source.clone();
        stream
            .for_each_owned_result(JavaLocalStreamSink::new(move |_| {
                observer.event('X');
                Ok(())
            }))
            .unwrap();
        rows.push(row("limit", source.0.position.get(), &source));
        let source = Source::new(4, 0x40);
        let stream = traversal(&source);
        source.take_trace();
        let observer = source.clone();
        let found = stream
            .any_match_owned_result(move |_| {
                observer.event('P');
                Ok(true)
            })
            .unwrap();
        rows.push(row("short", found, &source));
        rows.push(row("short-position", source.0.position.get(), &source));
        let source = Source::new(4, 0x14);
        let _stream = traversal(&source);
        rows.push(row("sorted-factory", 0, &source));
        let source = Source::new(4, 0x40);
        let stream = traversal(&source);
        source.take_trace();
        let observer = source.clone();
        assert!(
            stream
                .for_each_owned_result(JavaLocalStreamSink::new(move |_| {
                    observer.event('X');
                    Err(JavaException::new(
                        "IllegalArgumentException",
                        String::new(),
                    ))
                }))
                .is_err()
        );
        rows.push(row("bulk-failure", source.0.position.get(), &source));
        let source = Source::new(4, 0x40);
        let stream = traversal(&source);
        source.take_trace();
        let stream = stream.limit_owned_result(2).unwrap();
        let observer = source.clone();
        assert!(
            stream
                .for_each_owned_result(JavaLocalStreamSink::new(move |_| {
                    observer.event('X');
                    Err(JavaException::new(
                        "IllegalArgumentException",
                        String::new(),
                    ))
                }))
                .is_err()
        );
        rows.push(row("advance-failure", source.0.position.get(), &source));
        rows.join("\n") + "\n"
    }
    fn collect(stream: &JavaLocalStreamTraversal<i32>) -> Rc<RefCell<JavaNativeCollection<i32>>> {
        stream
            .collect_owned_result(
                Rc::new(RefCell::new(JavaNativeCollection::list(Vec::new(), true))),
                |allocation| {
                    let allocation = allocation.clone();
                    JavaLocalStreamSink::new(move |value| {
                        allocation.borrow_mut().list_add_result(value)?;
                        Ok(())
                    })
                },
            )
            .unwrap()
    }
    fn contents(values: &Rc<RefCell<JavaNativeCollection<i32>>>) -> Vec<i32> {
        let view = JavaListView::from_native_allocation_with_copy(values.clone(), |v| *v).unwrap();
        (0..view.size_result().unwrap())
            .map(|i| view.get_result(i).unwrap())
            .collect()
    }
    pub fn retained() -> String {
        let source = Source::new(2, 0);
        source.0.position.set(1);
        let values = collect(&traversal(&source));
        let alias = JavaListView::from_native_allocation_with_copy(values.clone(), |v| *v).unwrap();
        assert!(alias.shares_allocation_with(&values));
        let mut rows = vec![format!("before={:?}", contents(&values))];
        source.fire(2);
        rows.push(format!("after={:?}", contents(&values)));
        assert_eq!(alias.size_result().unwrap(), 2);
        let source = Source::new(2, 0);
        source.0.position.set(1);
        let mapped = collect(&traversal(&source).map_owned(|x| Ok(x + 10)));
        source.fire(2);
        rows.push(format!("mapped={:?}", contents(&mapped)));
        let source = Source::new(2, 0);
        source.0.position.set(1);
        let sum = Rc::new(Cell::new(0));
        let output = sum.clone();
        traversal(&source)
            .for_each_owned_result(JavaLocalStreamSink::new(move |v| {
                output.set(output.get() + v);
                Ok(())
            }))
            .unwrap();
        source.fire(2);
        rows.push(format!("sum={}", sum.get()));
        rows.join("\n") + "\n"
    }
    pub fn edges() {
        // No native Item:Clone requirement, no conflation of nullable item and missing item.
        struct Header(Rc<Cell<i32>>);
        let state = Rc::new(Cell::new(3));
        let held = Rc::new(RefCell::new(None::<Option<Header>>));
        let put = held.clone();
        let sink = JavaLocalStreamSink::new(move |v| {
            *put.borrow_mut() = Some(v);
            Ok(())
        });
        sink.accept_result(Some(Header(state.clone()))).unwrap();
        state.set(7);
        assert_eq!(held.borrow().as_ref().unwrap().as_ref().unwrap().0.get(), 7);
        sink.accept_result(None).unwrap();
        assert!(held.borrow().as_ref().unwrap().is_none());
        // Source owns callbacks, and can reenter cursor operations without a source or traversal guard.
        let source = Source::new(3, 0);
        let stream = traversal(&source);
        let nested = source.clone();
        stream
            .try_advance_owned_result(JavaLocalStreamSink::new(move |_| {
                nested.estimate_size_result()?;
                nested.try_advance_result(Some(Consumer::from_shared_fallible_fn(|_| Ok(()))))?;
                Ok(())
            }))
            .unwrap();
        assert_eq!(source.0.position.get(), 2);
        // Filter and map own captures; an action retained past terminal still updates its original canonical list.
        let source = Source::new(1, 0);
        let bias = Rc::new(Cell::new(10));
        let value = bias.clone();
        let pipeline = traversal(&source)
            .filter_owned(|x| Ok(x % 2 == 0))
            .map_owned(move |x| Ok(x + value.get()));
        let values = collect(&pipeline);
        bias.set(20);
        source.fire(2);
        assert_eq!(contents(&values), vec![10, 22]);
        source.fire(3);
        assert_eq!(contents(&values), vec![10, 22]);
        // A retained slice sink stops forwarding once its bound has been reached.
        let source = Source::new(3, 0);
        let values = collect(&traversal(&source).limit_owned_result(1).unwrap());
        source.fire(9);
        assert_eq!(contents(&values), vec![0]);
        // Source observes one stable wrapped Action identity through a terminal's repeated advances.
        let source = Source::new(4, 0);
        let stream = traversal(&source)
            .map_owned(|v| Ok(v))
            .filter_owned(|_| Ok(true))
            .limit_owned_result(3)
            .unwrap();
        let sink = JavaLocalStreamSink::new(|_| Ok(()));
        stream.try_advance_owned_result(sink.clone()).unwrap();
        let first = source
            .0
            .saved
            .borrow()
            .as_ref()
            .unwrap()
            .java_reference_identity();
        stream.try_advance_owned_result(sink.clone()).unwrap();
        assert_eq!(
            first,
            source
                .0
                .saved
                .borrow()
                .as_ref()
                .unwrap()
                .java_reference_identity()
        );
        assert_ne!(first, sink.java_reference_identity());
        // A distinct downstream sink gets a distinct complete wrapper. The source's retained
        // old Action still targets the old accumulator after a later advance with a new sink.
        let source = Source::new(8, 0);
        let pipeline = traversal(&source)
            .map_owned(|v| Ok(v + 10))
            .filter_owned(|_| Ok(true))
            .limit_owned_result(6)
            .unwrap();
        let first_values = Rc::new(RefCell::new(Vec::new()));
        let output = first_values.clone();
        let first_sink = JavaLocalStreamSink::new(move |v| {
            output.borrow_mut().push(v);
            Ok(())
        });
        pipeline
            .try_advance_owned_result(first_sink.clone())
            .unwrap();
        let old_action = source.0.saved.borrow().as_ref().unwrap().clone();
        let second_values = Rc::new(RefCell::new(Vec::new()));
        let output = second_values.clone();
        let second_sink = JavaLocalStreamSink::new(move |v| {
            output.borrow_mut().push(v);
            Ok(())
        });
        pipeline
            .try_advance_owned_result(second_sink.clone())
            .unwrap();
        let new_action = source.0.saved.borrow().as_ref().unwrap().clone();
        assert_ne!(
            old_action.java_reference_identity(),
            new_action.java_reference_identity()
        );
        old_action.accept_result(3).unwrap();
        assert_eq!(&*first_values.borrow(), &[10, 13]);
        assert_eq!(&*second_values.borrow(), &[11]);
        pipeline.try_advance_owned_result(first_sink).unwrap();
        assert_eq!(
            old_action.java_reference_identity(),
            source
                .0
                .saved
                .borrow()
                .as_ref()
                .unwrap()
                .java_reference_identity()
        );
        // Sync is an independent, actually transferable capability; no local capture is upgraded.
        let calls = Arc::new(Mutex::new(0));
        let output = calls.clone();
        let sync = JavaSyncStreamSink::new(move |v: i32| {
            *output.lock().unwrap() += v;
            Ok(())
        });
        let alias = sync.clone();
        std::thread::spawn(move || alias.accept_result(2).unwrap())
            .join()
            .unwrap();
        sync.accept_result(3).unwrap();
        assert_eq!(*calls.lock().unwrap(), 5);
        let state = Arc::new(std::sync::atomic::AtomicI64::new(0));
        let advance = state.clone();
        let bulk = state.clone();
        let sync = JavaSyncStreamTraversal::from_operations(
            0,
            || Ok(None),
            move |sink| {
                let value = advance.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if value >= 2 {
                    return Ok(false);
                }
                sink.accept_result(value as i32)?;
                Ok(true)
            },
            move |sink| {
                while bulk.load(std::sync::atomic::Ordering::SeqCst) < 2 {
                    let value = bulk.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    sink.accept_result(value as i32)?;
                }
                Ok(())
            },
        );
        let mapped = sync
            .map_owned(|v| Ok(v + 10))
            .filter_owned(|v| Ok(*v >= 10));
        let allocation = Arc::new(Mutex::new(JavaSyncNativeCollection::<i32>::list(
            Vec::new(),
            true,
        )));
        let same = allocation.clone();
        let result = std::thread::spawn(move || {
            mapped
                .collect_owned_result(allocation, |owner| {
                    let owner = owner.clone();
                    JavaSyncStreamSink::new(move |value| {
                        owner.lock().unwrap().list_add_result(value)?;
                        Ok(())
                    })
                })
                .unwrap()
        })
        .join()
        .unwrap();
        assert!(Arc::ptr_eq(&same, &result));
        assert_eq!(result.lock().unwrap().len(), 2);
        // A source-retained synchronized sink keeps the same real collection header after terminal.
        let saved = Arc::new(Mutex::new(None::<JavaSyncStreamSink<i32>>));
        let keep = saved.clone();
        let traversal = JavaSyncStreamTraversal::from_operations(
            0,
            || Ok(None),
            |_| Ok(false),
            move |sink| {
                *keep.lock().unwrap() = Some(sink.clone());
                sink.accept_result(1)
            },
        )
        .map_owned(|v| Ok(v + 10))
        .filter_owned(|v| Ok(*v > 0));
        let allocation = Arc::new(Mutex::new(JavaSyncNativeCollection::<i32>::list(
            Vec::new(),
            true,
        )));
        let original = allocation.clone();
        let result = traversal
            .collect_owned_result(allocation, |owner| {
                let owner = owner.clone();
                JavaSyncStreamSink::new(move |v| {
                    owner.lock().unwrap().list_add_result(v)?;
                    Ok(())
                })
            })
            .unwrap();
        let action = saved.lock().unwrap().as_ref().unwrap().clone();
        std::thread::spawn(move || action.accept_result(2).unwrap())
            .join()
            .unwrap();
        assert!(Arc::ptr_eq(&original, &result));
        let view = JavaListView::from_sync_native_allocation_with_copy(result, |v| *v).unwrap();
        assert_eq!(view.get_result(0).unwrap(), 11);
        assert_eq!(view.get_result(1).unwrap(), 12);
        // Selected exact-size capability wins; count does not invoke producer or map callback.
        let queries = Rc::new(Cell::new(0));
        let query = queries.clone();
        let exact = JavaLocalStreamTraversal::<i32>::from_operations(
            0x40,
            move || {
                query.set(query.get() + 1);
                Ok(Some(7))
            },
            |_| panic!("unexpected advance"),
            |_| panic!("unexpected bulk"),
        );
        assert_eq!(
            exact
                .map_owned::<i32, _>(|_| panic!("sized count must skip mapper"))
                .count_owned_result()
                .unwrap(),
            7
        );
        assert_eq!(queries.get(), 1);
    }
}
