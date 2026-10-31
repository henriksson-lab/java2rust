// Mutable builder storage keeps capacity/backing separate from logical count.
// A source CharSequence can reenter the destination while append is reading it.
#[derive(Debug)]
pub struct JavaBuilderStorage {
    state: std::sync::Mutex<JavaBuilderState>,
    monitor: Option<JavaMonitor>,
}
#[derive(Debug)]
struct JavaBuilderState {
    data: std::sync::Arc<std::sync::Mutex<Vec<u16>>>,
    count: usize,
    latin1: bool,
}
impl JavaBuilderState {
    fn ensure_capacity(&mut self, minimum: usize) {
        let old = self.data.lock().unwrap_or_else(|p| p.into_inner());
        if minimum <= old.len() { return; }
        let capacity = old.len().saturating_mul(2).saturating_add(2).max(minimum);
        let mut next = old.clone(); next.resize(capacity, 0); drop(old);
        self.data = std::sync::Arc::new(std::sync::Mutex::new(next));
    }
    fn inflate(&mut self) {
        if !self.latin1 { return; }
        let old = self.data.lock().unwrap_or_else(|p| p.into_inner());
        let mut next = vec![0; old.len()];
        let count = self.count.min(old.len()); next[..count].copy_from_slice(&old[..count]);
        drop(old);
        self.data = std::sync::Arc::new(std::sync::Mutex::new(next));
        self.latin1 = false;
    }
}
pub struct JavaBuilderGuard<'a> {
    state: std::sync::MutexGuard<'a, JavaBuilderState>,
    view: JavaUtf16,
    dirty: bool,
    _monitor: Option<JavaMonitorGuard<'a>>,
}
impl std::ops::Deref for JavaBuilderGuard<'_> {
    type Target = JavaUtf16;
    fn deref(&self) -> &JavaUtf16 { &self.view }
}
impl std::ops::DerefMut for JavaBuilderGuard<'_> {
    fn deref_mut(&mut self) -> &mut JavaUtf16 { self.dirty = true; &mut self.view }
}
impl Drop for JavaBuilderGuard<'_> {
    fn drop(&mut self) {
        if !self.dirty { return; }
        let units = self.view.units();
        self.state.ensure_capacity(units.len());
        if units.iter().any(|unit| *unit > 0xff) { self.state.inflate(); }
        self.state.data.lock().unwrap_or_else(|p| p.into_inner())[..units.len()].copy_from_slice(units);
        self.state.count = units.len();
    }
}
impl JavaBuilderStorage {
    pub fn new(value: JavaUtf16, capacity: usize, synchronized: bool) -> Self {
        let count = value.units().len();
        let latin1 = value.units().iter().all(|unit| *unit <= 0xff);
        let mut data = value.units().to_vec(); data.resize(capacity.max(count), 0);
        Self { state: std::sync::Mutex::new(JavaBuilderState {
            data: std::sync::Arc::new(std::sync::Mutex::new(data)), count, latin1,
        }), monitor: synchronized.then(JavaMonitor::new) }
    }
    fn enter(&self) -> Option<JavaMonitorGuard<'_>> { self.monitor.as_ref().map(JavaMonitor::enter) }
    pub fn lock(&self) -> std::sync::LockResult<JavaBuilderGuard<'_>> {
        let monitor = self.enter();
        let state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        let mut units = state.data.lock().unwrap_or_else(|p| p.into_inner()).clone();
        units.resize(state.count, 0);
        Ok(JavaBuilderGuard { state, view: JavaUtf16::from_units(units), dirty: false, _monitor: monitor })
    }
    pub fn capacity(&self) -> i32 {
        let _monitor = self.enter();
        let state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        let capacity = state.data.lock().unwrap_or_else(|p| p.into_inner()).len();
        capacity as i32
    }
    pub fn ensure_capacity(&self, minimum: i32) {
        let _monitor = self.enter();
        if minimum > 0 { self.state.lock().unwrap_or_else(|p| p.into_inner()).ensure_capacity(minimum as usize); }
    }
    pub fn trim_to_size(&self) {
        let _monitor = self.enter();
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        let mut data = state.data.lock().unwrap_or_else(|p| p.into_inner()).clone();
        data.resize(state.count, 0);
        state.data = std::sync::Arc::new(std::sync::Mutex::new(data));
    }
    fn write_unit(data: &std::sync::Arc<std::sync::Mutex<Vec<u16>>>, index: usize, unit: u16) -> Result<(), JavaException> {
        let mut data = data.lock().unwrap_or_else(|p| p.into_inner());
        let length = data.len();
        let place = data.get_mut(index).ok_or_else(|| JavaException::new("ArrayIndexOutOfBoundsException", format!("Index {index} out of bounds for length {length}")))?;
        *place = unit; Ok(())
    }
    fn append_units(&self, units: JavaUtf16) {
        self.lock().unwrap_or_else(|p| p.into_inner()).push_text(&units);
    }
    pub fn append_sequence(&self, value: Option<JavaLocalCharSequence>) -> Result<(), JavaException> {
        let _monitor = self.enter();
        let Some(value) = value else { self.append_units(JavaUtf16::from_scalar("null")); return Ok(()); };
        // Concrete String/AbstractStringBuilder use their native copy paths;
        // arbitrary source implementations execute the checked read protocol.
        if let JavaSequenceCarrier::Native(native) = &value {
            if native.is_string() || native.is_string_builder() || native.is_string_buffer() {
                self.append_units(native.java_text_view().into_owned()); return Ok(());
            }
        }
        let end = value.java_sequence_length_result()?;
        self.append_range(Some(value), 0, end)
    }
    pub fn append_range(&self, value: Option<JavaLocalCharSequence>, start: i32, end: i32) -> Result<(), JavaException> {
        let _monitor = self.enter();
        let value = value.unwrap_or_else(|| JavaLocalCharSequence::from_native(JavaString::intern_literal("null")));
        let length = value.java_sequence_length_result()?;
        if start < 0 || end < start || end > length {
            return Err(JavaException::new("IndexOutOfBoundsException", format!("Range [{start}, {end}) out of bounds for length {length}")));
        }
        let amount = (end - start) as usize;
        let (data, mut position, latin1) = {
            let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
            let minimum = state.count + amount; state.ensure_capacity(minimum);
            (state.data.clone(), state.count, state.latin1)
        };
        for index in start..end {
            let unit = value.java_sequence_char_at_result(index)?.as_u16();
            if latin1 && unit > 0xff {
                let data = {
                    let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
                    state.count = position; state.inflate(); state.data.clone()
                };
                // Compact-buffer inflation re-reads this character through
                // the UTF16 loop; selected callbacks/errors must occur twice.
                for remaining in index..end {
                    let unit = value.java_sequence_char_at_result(remaining)?.as_u16();
                    Self::write_unit(&data, position, unit)?; position += 1;
                }
                self.state.lock().unwrap_or_else(|p| p.into_inner()).count += (end - index) as usize;
                return Ok(());
            }
            Self::write_unit(&data, position, unit)?; position += 1;
        }
        self.state.lock().unwrap_or_else(|p| p.into_inner()).count += amount;
        Ok(())
    }
}
