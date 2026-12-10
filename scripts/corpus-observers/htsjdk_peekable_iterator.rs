mod probe {
    use std::{
        any::Any,
        cell::{Cell, RefCell},
        rc::Rc,
    };
    use translated::{
        CloserUtil, JavaClass, JavaErasedValue, JavaException, JavaIterator,
        JavaIteratorOriginalReference, JavaNativeCloseable, JavaNativeCollection,
        JavaNativePublicMethod, JavaReferenceIdentity, JavaString, PeekableIterator,
        java_erased_object_downcast_ref,
    };

    type Peek = Rc<RefCell<PeekableIterator<JavaString>>>;

    struct ClosingCursor {
        values: RefCell<std::vec::IntoIter<Option<JavaString>>>,
        closes: Cell<i32>,
        failure: Option<JavaException>,
        reenter: RefCell<std::rc::Weak<RefCell<PeekableIterator<JavaString>>>>,
    }

    impl ClosingCursor {
        fn close(&self) -> Result<(), JavaException> {
            self.closes.set(self.closes.get() + 1);
            let reentrant_owner = self.reenter.borrow().upgrade();
            if let Some(owner) = reentrant_owner {
                assert_eq!(item(PeekableIterator::next_with_outer(owner)?), "reentrant");
            }
            self.failure.clone().map_or_else(|| Ok(()), Err)
        }
    }

    const CURSOR_CLASS: &str = "HtsjdkPeekableIteratorOracle$ClosingCursor";
    const REFLECTIVE_CLASS: &str = "HtsjdkPeekableIteratorOracle$PublicCloseMethod";

    fn closing_header(cursor: &Rc<ClosingCursor>) -> JavaErasedValue {
        let class = JavaClass::<()>::synthetic_literal_with_parents(
            CURSOR_CLASS,
            "ClosingCursor",
            &[
                "java.lang.Object",
                "java.util.Iterator",
                "java.io.Closeable",
                "java.lang.AutoCloseable",
            ],
        )
        .unwrap();
        let receiver = cursor.clone();
        JavaErasedValue::from_unprojected_source_reference(cursor.clone())
            .with_java_runtime_class(class)
            .with_source_interface_projection::<JavaNativeCloseable, _>(move || {
                let receiver = receiver.clone();
                JavaNativeCloseable::from_checked(move || receiver.close())
            })
    }

    fn cursor(
        values: Vec<Option<JavaString>>,
        failure: Option<JavaException>,
    ) -> Result<(Rc<ClosingCursor>, Peek), JavaException> {
        let holder = Rc::new(ClosingCursor {
            values: RefCell::new(values.into_iter()),
            closes: Cell::new(0),
            failure,
            reenter: RefCell::new(std::rc::Weak::new()),
        });
        let (has_next, next) = (holder.clone(), holder.clone());
        let traversal = JavaIterator::new_live(
            move || Ok(next_remaining(&has_next)),
            move || {
                next.values
                    .borrow_mut()
                    .next()
                    .ok_or_else(|| JavaException::new("NoSuchElementException", "cursor exhausted"))
            },
            || {
                Err(JavaException::new(
                    "UnsupportedOperationException",
                    "remove",
                ))
            },
        );
        let traversal =
            traversal.with_original_reference(JavaIteratorOriginalReference::from_source(
                closing_header(&holder),
                Rc::as_ptr(&holder).cast(),
                CURSOR_CLASS,
            ));
        let peekable = PeekableIterator::new(Some(traversal))?;
        Ok((holder, peekable))
    }

    fn next_remaining(cursor: &ClosingCursor) -> bool {
        cursor.values.borrow().len() != 0
    }

    fn item(value: Option<JavaString>) -> String {
        value.map_or_else(
            || "null".into(),
            |text| String::from_utf16_lossy(text.units()),
        )
    }

    fn items(values: Vec<Option<JavaString>>) -> String {
        format!(
            "[{}]",
            values.into_iter().map(item).collect::<Vec<_>>().join(", ")
        )
    }

    fn text(value: &str) -> Option<JavaString> {
        Some(JavaString::fresh(value))
    }

    fn same(value: Option<JavaString>, expected: &JavaString) -> bool {
        value.is_some_and(|value| {
            value.java_reference_identity() == expected.java_reference_identity()
        })
    }

    struct PublicCloseMethod(Cell<i32>);

    fn reflective_close(value: &dyn Any) -> Option<Result<(), JavaException>> {
        let receiver = java_erased_object_downcast_ref::<Rc<PublicCloseMethod>, dyn Any>(value)?;
        receiver.0.set(receiver.0.get() + 1);
        Some(Ok(()))
    }

    static PUBLIC_CLOSE: JavaNativePublicMethod = JavaNativePublicMethod {
        binary: REFLECTIVE_CLASS,
        package: "",
        declaring_class_is_public: true,
        name: "close",
        invoke: reflective_close,
    };

    pub fn run() -> Result<(), JavaException> {
        let first = JavaString::fresh("first");
        let (delegate, peekable) = cursor(
            vec![Some(first.clone()), None, text("last")],
            Some(JavaException::new("IOException", "close failed")),
        )?;
        let initial_peeks = same(PeekableIterator::peek_with_outer(peekable.clone()), &first)
            && same(PeekableIterator::peek_with_outer(peekable.clone()), &first);
        println!(
            "peek={}|{}",
            initial_peeks,
            same(PeekableIterator::next_with_outer(peekable.clone())?, &first)
        );
        println!(
            "storedNull={}|{}|{}",
            PeekableIterator::has_next_with_outer(peekable.clone()),
            item(PeekableIterator::peek_with_outer(peekable.clone())),
            item(PeekableIterator::next_with_outer(peekable.clone())?)
        );
        println!(
            "afterNull={}|{}",
            PeekableIterator::has_next_with_outer(peekable.clone()),
            item(PeekableIterator::next_with_outer(peekable.clone())?)
        );
        println!(
            "exhausted={}|{}",
            PeekableIterator::has_next_with_outer(peekable.clone()),
            item(PeekableIterator::next_with_outer(peekable.clone())?)
        );
        let remove = PeekableIterator::remove_with_outer(peekable.clone()).unwrap_err();
        assert!(remove.is_instance(&["UnsupportedOperationException"]));
        println!("remove={}", item(remove.get_message()));
        PeekableIterator::close_with_outer(peekable)?;
        println!("checkedClose={}", delegate.closes.get());

        let (list_source, list_cursor) = cursor(vec![text("a"), text("b")], None)?;
        println!(
            "list={}|{}",
            items(PeekableIterator::to_list_with_outer(list_cursor)?),
            list_source.closes.get()
        );
        let (stream_source, stream_cursor) = cursor(vec![text("c"), text("d")], None)?;
        let stream = PeekableIterator::stream_with_outer(stream_cursor)?;
        let streamed = stream
            .into_iter_once_result()?
            .collect::<Result<Vec<_>, _>>()?;
        println!("stream={}|{}", items(streamed), stream_source.closes.get());
        stream.close_result()?;
        stream.close_result()?;
        println!("streamClose={}", stream_source.closes.get());

        let reflective = Rc::new(PublicCloseMethod(Cell::new(0)));
        let class = JavaClass::<()>::synthetic_literal_with_parents(
            REFLECTIVE_CLASS,
            "PublicCloseMethod",
            &["java.lang.Object"],
        )?;
        PUBLIC_CLOSE.register(&class).unwrap();
        PUBLIC_CLOSE.register(&class).unwrap();
        let header = JavaErasedValue::from_unprojected_source_reference(reflective.clone())
            .with_java_runtime_class(class);
        let list = Rc::new(RefCell::new(JavaNativeCollection::list(
            vec![
                None,
                Some(Box::new(JavaString::fresh("plain")) as Box<dyn Any>),
                Some(Box::new(header)),
                Some(Box::new(closing_header(&delegate))),
            ],
            false,
        )));
        CloserUtil::close_list(&list)?;
        println!(
            "knownClose={}|{}",
            reflective.0.get(),
            delegate.closes.get()
        );

        let (reentering, reentered) = cursor(vec![text("reentrant"), text("after")], None)?;
        *reentering.reenter.borrow_mut() = Rc::downgrade(&reentered);
        PeekableIterator::close_with_outer(reentered.clone())?;
        assert_eq!(item(PeekableIterator::peek_with_outer(reentered)), "after");
        assert_eq!(reentering.closes.get(), 1);
        let unchecked = JavaException::new("AssertionError", "close failed unchecked");
        let (_, unchecked_cursor) = cursor(Vec::new(), Some(unchecked.clone()))?;
        let actual = PeekableIterator::close_with_outer(unchecked_cursor).unwrap_err();
        assert_eq!(actual.reference_identity(), unchecked.reference_identity());
        Ok(())
    }
}

fn main() {
    probe::run().unwrap();
}
