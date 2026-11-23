//! Owning PrintWriter state over an explicitly supplied delegate protocol.
//! This core supplies no Java type/provider admission or monitor implementation.
//! A delegate's Clone retains its original destination and monitor; it is an
//! owning-header copy, not a Java virtual call or a new writer allocation.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaPrintWriterFailureKind {
    Io,
    Interrupted,
    Propagate,
}

/// The selected adapter owns Java virtual dispatch, exception classification,
/// and the original Writer.lock monitor. No Send/Sync bound is imposed: local
/// SOURCE delegates need not acquire a synchronized representation.
pub trait JavaPrintWriterDelegate: Clone {
    type Text: Clone;
    type Error;

    /// The same reentrant Java monitor must be used by every retained clone.
    /// A plain nonreentrant Rust Mutex is not an implementation of this hook.
    fn with_lock<R>(&self, action: impl FnOnce() -> R) -> R;
    fn literal_text(&self, text: &'static str) -> Self::Text;
    fn write_string_range(&self, text: &Self::Text, offset: i32, length: i32)
        -> Result<(), Self::Error>;
    fn write_string_whole(&self, text: &Self::Text) -> Result<(), Self::Error>;
    fn text_len(&self, text: &Self::Text) -> i32;
    fn flush(&self) -> Result<(), Self::Error>;
    fn close(&self) -> Result<(), Self::Error>;
    /// Some only when the current out is itself a PrintWriter. Any error here
    /// is propagated; this query is not an additional IOException catch site.
    fn nested_print_writer_error(&self) -> Option<Result<bool, Self::Error>>;
    /// This query belongs to the initially captured psOut, even after close.
    fn print_stream_error(&self) -> Option<Result<bool, Self::Error>>;
    fn classify(&self, error: &Self::Error) -> JavaPrintWriterFailureKind;
    fn interrupt_current_thread(&self);
    /// IOException("Stream closed") for ensureOpen failures.
    fn closed_error(&self) -> Self::Error;
    /// Unchecked null-out error when a callback closes out before auto-flush.
    fn null_out_error(&self) -> Self::Error;
}

struct JavaPrintWriterCoreState<D: JavaPrintWriterDelegate> {
    // Keep the initial delegate as the Writer.lock and persistent psOut receipt.
    initial: D,
    out: std::sync::Mutex<Option<D>>,
    trouble: std::sync::atomic::AtomicBool,
    auto_flush: bool,
    line_separator: D::Text,
}

pub struct JavaPrintWriterCore<D: JavaPrintWriterDelegate> {
    state: std::sync::Arc<JavaPrintWriterCoreState<D>>,
}

impl<D: JavaPrintWriterDelegate> Clone for JavaPrintWriterCore<D> {
    fn clone(&self) -> Self { Self { state: self.state.clone() } }
}
impl<D: JavaPrintWriterDelegate> std::fmt::Debug for JavaPrintWriterCore<D> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JavaPrintWriterCore").field("identity", &self.identity()).finish()
    }
}
impl<D: JavaPrintWriterDelegate> PartialEq for JavaPrintWriterCore<D> {
    fn eq(&self, other: &Self) -> bool { self.same_reference(other) }
}
impl<D: JavaPrintWriterDelegate> Eq for JavaPrintWriterCore<D> {}
impl<D: JavaPrintWriterDelegate> std::hash::Hash for JavaPrintWriterCore<D> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.identity(), state);
    }
}

impl<D: JavaPrintWriterDelegate> JavaPrintWriterCore<D> {
    pub fn new(delegate: D, auto_flush: bool, line_separator: D::Text) -> Self {
        Self { state: std::sync::Arc::new(JavaPrintWriterCoreState {
            out: std::sync::Mutex::new(Some(delegate.clone())), initial: delegate,
            trouble: std::sync::atomic::AtomicBool::new(false), auto_flush, line_separator,
        }) }
    }
    pub fn identity(&self) -> *const () { std::sync::Arc::as_ptr(&self.state).cast() }
    pub fn java_reference_identity(&self) -> *const () { self.identity() }
    pub fn same_reference(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.state, &other.state)
    }
    pub fn is_open(&self) -> bool {
        self.state.out.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).is_some()
    }
    // Only a certified retaining header clone happens under the private state
    // mutex. Every delegate protocol call occurs after this guard is dropped.
    fn current_out(&self) -> Option<D> {
        self.state.out.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }
    fn ensure_open(&self) -> Result<D, D::Error> {
        self.current_out().ok_or_else(|| self.state.initial.closed_error())
    }
    pub fn set_error(&self) {
        self.state.trouble.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    pub fn clear_error(&self) {
        self.state.trouble.store(false, std::sync::atomic::Ordering::Relaxed);
    }
    fn io_completion(&self, result: Result<(), D::Error>, interrupt_write: bool)
        -> Result<(), D::Error>
    {
        match result {
            Ok(()) => Ok(()),
            Err(error) => match self.state.initial.classify(&error) {
                JavaPrintWriterFailureKind::Io => { self.set_error(); Ok(()) }
                JavaPrintWriterFailureKind::Interrupted if interrupt_write => {
                    self.state.initial.interrupt_current_thread(); Ok(())
                }
                JavaPrintWriterFailureKind::Interrupted => { self.set_error(); Ok(()) }
                JavaPrintWriterFailureKind::Propagate => Err(error),
            },
        }
    }
    /// Keep overload-specific validation and virtual dispatch inside the Java
    /// write boundary. In particular, a closed writer suppresses its IOException
    /// before a delegate can inspect a null array or invalid range.
    pub fn write_delegate<F>(&self, action: F) -> Result<(), D::Error>
    where F: FnOnce(D) -> Result<(), D::Error> {
        self.state.initial.with_lock(|| {
            let result = self.ensure_open().and_then(action);
            self.io_completion(result, true)
        })
    }
    pub fn write_string_range(&self, text: &D::Text, offset: i32, length: i32)
        -> Result<(), D::Error>
    {
        self.write_delegate(|out| out.write_string_range(text, offset, length))
    }
    pub fn print_string(&self, text: Option<&D::Text>) -> Result<(), D::Error> {
        match text {
            Some(text) => self.write_string_range(text, 0, self.state.initial.text_len(text)),
            None => {
                let text = self.state.initial.literal_text("null");
                self.write_string_range(&text, 0, self.state.initial.text_len(&text))
            }
        }
    }
    pub fn new_line(&self) -> Result<(), D::Error> {
        self.state.initial.with_lock(|| {
            let result = (|| {
                self.ensure_open()?.write_string_whole(&self.state.line_separator)?;
                if self.state.auto_flush {
                    // Java reads out again after write(String). A reentrant
                    // callback may have closed it; do not flush a stale header.
                    let out = self.current_out().ok_or_else(|| self.state.initial.null_out_error())?;
                    out.flush()?;
                }
                Ok(())
            })();
            self.io_completion(result, true)
        })
    }
    pub fn println_string(&self, text: Option<&D::Text>) -> Result<(), D::Error> {
        self.state.initial.with_lock(|| {
            // JDK19 calls print(s), then println(); neither is an optimized
            // combined write, and both reacquire the reentrant Writer.lock.
            self.print_string(text)?;
            self.new_line()
        })
    }
    pub fn println_object<F>(&self, convert: F) -> Result<(), D::Error>
    where F: FnOnce() -> Result<Option<D::Text>, D::Error>
    {
        // String.valueOf(Object) precedes monitor acquisition and still runs
        // when the writer is closed. The resulting header survives both writes.
        let text = convert()?;
        self.println_string(text.as_ref())
    }
    pub fn flush(&self) -> Result<(), D::Error> {
        self.state.initial.with_lock(|| {
            let result = self.ensure_open().and_then(|out| out.flush());
            self.io_completion(result, false)
        })
    }
    pub fn close(&self) -> Result<(), D::Error> {
        self.state.initial.with_lock(|| {
            let Some(out) = self.current_out() else { return Ok(()); };
            match out.close() {
                Ok(()) => {
                    // No mutex guard crossed the delegate close callback.
                    *self.state.out.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
                    Ok(())
                }
                Err(error) => {
                    // A failed IO close leaves out as-is, allowing retry. A
                    // reentrant successful close may already have cleared it.
                    self.io_completion(Err(error), false)
                }
            }
        })
    }
    pub fn check_error(&self) -> Result<bool, D::Error> {
        if self.is_open() { self.flush()?; }
        if let Some(out) = self.current_out() {
            if let Some(result) = out.nested_print_writer_error() { return result; }
        }
        if let Some(result) = self.state.initial.print_stream_error() { return result; }
        Ok(self.state.trouble.load(std::sync::atomic::Ordering::Relaxed))
    }
}
