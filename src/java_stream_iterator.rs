// Included in the emitted native stream runtime, after the owned traversal API.
// This Java iterator boundary deliberately does not use the fused Rust
// convenience iterators used by consuming terminals.
fn java_stream_iterator_prefetch<T: 'static>(
    traversal: &JavaLocalStreamTraversal<T>,
    pending: &std::rc::Rc<std::cell::RefCell<Option<T>>>,
    sink: &JavaLocalStreamSink<T>,
) -> Result<bool, JavaException> {
    if pending.borrow().is_some() {
        return Ok(true);
    }
    // Neither the pending-value cell nor the JavaIterator dispatch cell is
    // borrowed while a source/generator callback runs. A source may deliver a
    // value and then throw; retain that delivered value just as the Java
    // spliterator-to-iterator adapter retains its accepted element.
    traversal.try_advance_owned_result(sink.clone())?;
    let ready = pending.borrow().is_some();
    Ok(ready)
}

impl<T: 'static> JavaStream<T> {
    /// Claim this exact stream stage now, but pull no element until hasNext or
    /// next. Iterator aliases share the pending owning value, without T:Clone.
    pub fn iterator_result(&self) -> Result<JavaIterator<T>, JavaException> {
        let traversal = self.take_source()?.into_owned_traversal();
        let pending = std::rc::Rc::new(std::cell::RefCell::new(None::<T>));
        let output = pending.clone();
        let sink = JavaLocalStreamSink::new(move |value| {
            *output.borrow_mut() = Some(value);
            Ok(())
        });
        let has_source = traversal.clone();
        let has_pending = pending.clone();
        let has_sink = sink.clone();
        Ok(JavaIterator::new_live(
            move || java_stream_iterator_prefetch(&has_source, &has_pending, &has_sink),
            move || {
                if !java_stream_iterator_prefetch(&traversal, &pending, &sink)? {
                    return Err(JavaException::new(
                        "NoSuchElementException",
                        "Java iterator has no more elements".to_string(),
                    ));
                }
                let value = pending.borrow_mut().take();
                value.ok_or_else(|| {
                    JavaException::new(
                        "NoSuchElementException",
                        "Java iterator has no more elements".to_string(),
                    )
                })
            },
            || {
                Err(JavaException::new(
                    "UnsupportedOperationException",
                    "stream iterator does not support remove".to_string(),
                ))
            },
        ))
    }
}
