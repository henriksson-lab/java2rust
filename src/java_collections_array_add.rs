/// The stock Collections.addAll reads each reference from the original
/// varargs array after the preceding insertion has completed.
pub fn java_collections_add_all_array_result<T: Clone, D>(
    destination: Option<&D>,
    array: Option<&std::rc::Rc<std::cell::RefCell<Vec<T>>>>,
    mut add: impl FnMut(&D, T) -> Result<bool, JavaException>,
) -> Result<bool, JavaException> {
    let array = array.ok_or_else(|| {
        JavaException::new(
            "NullPointerException",
            "Collections.addAll array is null".to_string(),
        )
    })?;
    let length = array.borrow().len();
    let mut changed = false;
    for index in 0..length {
        let element = array.borrow()[index].clone();
        let destination = destination.ok_or_else(|| {
            JavaException::new(
                "NullPointerException",
                "Collections.addAll destination is null".to_string(),
            )
        })?;
        changed |= add(destination, element)?;
    }
    Ok(changed)
}
