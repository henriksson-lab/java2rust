pub fn java_native_sync_primitive_arraycopy<T: Copy>(
    source: Option<std::sync::Arc<std::sync::Mutex<Vec<T>>>>,
    from: i32,
    destination: Option<std::sync::Arc<std::sync::Mutex<Vec<T>>>>,
    to: i32,
    length: i32,
) -> Result<(), JavaException> {
    let null = || JavaException::from_open_cause_constructor("NullPointerException", None);
    let source = source.ok_or_else(null)?;
    let destination = destination.ok_or_else(null)?;
    let bounds =
        || JavaException::from_open_cause_constructor("ArrayIndexOutOfBoundsException", None);
    let from = usize::try_from(from).map_err(|_| bounds())?;
    let to = usize::try_from(to).map_err(|_| bounds())?;
    let length = usize::try_from(length).map_err(|_| bounds())?;
    let source_range = from..from.checked_add(length).ok_or_else(bounds)?;
    let destination_range = to..to.checked_add(length).ok_or_else(bounds)?;
    if std::sync::Arc::ptr_eq(&source, &destination) {
        let mut array = source.lock().unwrap_or_else(|error| error.into_inner());
        if source_range.end > array.len() || destination_range.end > array.len() {
            return Err(bounds());
        }
        array.copy_within(source_range, to);
        return Ok(());
    }

    // Complete the source read before acquiring another array. Calls in
    // opposite directions can share arrays without interlocking loans.
    let values = source
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(source_range)
        .ok_or_else(bounds)?
        .to_vec();
    let mut destination = destination
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    destination
        .get_mut(destination_range)
        .ok_or_else(bounds)?
        .copy_from_slice(&values);
    Ok(())
}
