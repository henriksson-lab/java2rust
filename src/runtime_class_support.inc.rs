// An explicitly selected ordinary provider exports its complete transitive
// ancestry. This is independent of hidden implementation-class registration,
// finality, constructor inventory and Class.forName loading permission.
fn java_provider_runtime_classes() -> &'static std::sync::Mutex<std::collections::HashMap<String, Vec<String>>> {
    static CLASSES: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Vec<String>>>> = std::sync::OnceLock::new();
    CLASSES.get_or_init(Default::default)
}
fn java_provider_runtime_class_parents(name: &str) -> Option<Vec<String>> {
    java_provider_runtime_classes().lock().unwrap_or_else(|error| error.into_inner()).get(name).cloned()
}
fn java_provider_runtime_class(name: &'static str, parents: &'static [&'static str]) -> Result<JavaClass<()>, JavaException> {
    let literal_name = name;
    let name = java_runtime_class_canonical_name(name);
    let mut parents = parents.iter().map(|parent| java_runtime_class_canonical_name(parent)).collect::<Vec<_>>();
    parents.sort(); parents.dedup();
    if parents.iter().any(|parent| parent == &name) {
        return Err(JavaException::new("LinkageError", "provider class ancestry contains itself"));
    }
    {
        let mut classes = java_provider_runtime_classes().lock().unwrap_or_else(|error| error.into_inner());
        if let Some(previous) = classes.get(&name) {
            if previous != &parents {
                return Err(JavaException::new("LinkageError", "inconsistent provider class ancestry"));
            }
        } else { classes.insert(name.clone(), parents); }
    }
    Ok(JavaClass::literal(literal_name))
}

// Functional implementation classes are registered only by a certified
// allocation birth. This extends metadata queries; it is not a Class.forName
// lookup, source type declaration, or reflective constructor inventory.
// Names belong to the current compiled class world. Separate class-loader or
// source-version namespaces remain the existing JavaClass identity limitation.
#[derive(Clone, Debug, PartialEq, Eq)]
struct JavaSyntheticRuntimeClassMetadata {
    simple: String,
    parents: Vec<String>,
}
fn java_synthetic_runtime_classes() -> &'static std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, JavaSyntheticRuntimeClassMetadata>>
> {
    static CLASSES: std::sync::OnceLock<std::sync::Mutex<
        std::collections::HashMap<String, JavaSyntheticRuntimeClassMetadata>
    >> = std::sync::OnceLock::new();
    &CLASSES
}
fn java_synthetic_runtime_class_metadata(name: &str) -> Option<JavaSyntheticRuntimeClassMetadata> {
    let classes = java_synthetic_runtime_classes().get()?;
    // No Java/user operations run under this native metadata lock. Recovering
    // a poisoned lock retains an otherwise valid Rust-owned map.
    let classes = classes.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    classes.get(name).cloned()
}
fn java_register_synthetic_runtime_class(
    name: &'static str, simple: &'static str, parents: &'static [&'static str],
) -> Result<(), JavaException> {
    let name = java_runtime_class_canonical_name(name);
    let mut parents = parents.iter().map(|parent| java_runtime_class_canonical_name(parent)).collect::<Vec<_>>();
    parents.sort(); parents.dedup();
    let metadata = JavaSyntheticRuntimeClassMetadata { simple: simple.to_owned(), parents };
    let classes = java_synthetic_runtime_classes().get_or_init(Default::default);
    let mut classes = classes.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(previous) = classes.get(&name) {
        if previous != &metadata {
            return Err(JavaException::new("LinkageError", "inconsistent synthetic runtime class metadata".to_string()));
        }
    } else {
        classes.insert(name, metadata);
    }
    Ok(())
}
// A class-kind answer is positive metadata only. It grants no loading,
// initialization, backend, header or Number-invocation capability.
fn java_runtime_class_interface_kind(name: &str) -> Option<bool> {
    let name = java_runtime_class_canonical_name(name);
    if java_synthetic_runtime_class_metadata(&name).is_some()
        || java_runtime_class_primitive_code(&name).is_some()
        || java_runtime_class_component(&name).is_some() { return Some(false); }
    match name.as_str() {
/* CLASS_INTERFACE_KIND */
        _ => None,
    }
}

fn java_runtime_class_canonical_name(name: &str) -> String {
    if let Some(component)=name.strip_suffix("[]") {
        let component=java_runtime_class_canonical_name(component);
        return if component.starts_with('[') { format!("[{component}") }
        else if let Some(code)=java_runtime_class_primitive_code(&component) { format!("[{code}") }
        else { format!("[L{component};") };
    }
    if let Some(component)=name.strip_prefix("[L").and_then(|v|v.strip_suffix(';')) {
        return format!("[L{};",java_runtime_class_canonical_name(component));
    }
    if let Some(component)=name.strip_prefix("[[") { return format!("[{}",java_runtime_class_canonical_name(&format!("[{component}"))); }
    match name {
/* CLASS_ALIASES */
        _ => name,
    }.to_string()
}
fn java_runtime_class_primitive_code(name: &str) -> Option<char> {
    Some(match name { "boolean"=>'Z',"byte"=>'B',"short"=>'S',"char"=>'C',"int"=>'I',"long"=>'J',"float"=>'F',"double"=>'D',"void"=>'V',_=>return None })
}
fn java_runtime_class_enum_kind(name: &str) -> Option<bool> {
    if java_synthetic_runtime_class_metadata(name).is_some() { return Some(false); }
    if name.starts_with('[') || java_runtime_class_primitive_code(name).is_some() { return Some(false); }
    match name {
/* CLASS_ENUM_KIND */
        _ => None,
    }
}
fn java_runtime_class_component(name: &str) -> Option<String> {
    let component=name.strip_prefix('[')?;
    Some(if let Some(value)=component.strip_prefix('L').and_then(|v|v.strip_suffix(';')) {value.to_string()}
    else if component.starts_with('[') {component.to_string()}
    else {match component {"Z"=>"boolean","B"=>"byte","S"=>"short","C"=>"char","I"=>"int","J"=>"long","F"=>"float","D"=>"double",_=>return None}.to_string()})
}
fn java_reference_array_store_check(
    class: Option<&str>, index: i32, length: usize, actual: Option<&str>,
) -> Result<(), JavaException> {
    if index < 0 || index as usize >= length {
        return Err(JavaException::new("ArrayIndexOutOfBoundsException", index.to_string()));
    }
    // Null is assignable to every reference component, even if a class is
    // unavailable at an otherwise valid typed boundary.
    let Some(actual) = actual else { return Ok(()); };
    let component = class.and_then(java_runtime_class_component).ok_or_else(||
        JavaException::new("UnsupportedOperationException", "Missing reference array component metadata"))?;
    if java_runtime_class_is_assignable(&component, actual)? { Ok(()) }
    else { Err(JavaException::new("ArrayStoreException", actual)) }
}
// This finite JDK closure is distinct from the partial nominal fact table.
// It proves Class ancestry only, never native payload/backend/header authority.
fn java_runtime_class_closed_native_ancestors(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "java.lang.String" => Some(&[/* CLOSED_NATIVE_STRING_ANCESTORS */]),
        "java.io.File" => Some(&["java.lang.Object", "java.io.Serializable", "java.lang.Comparable"]),
        "java.io.InputStream" => Some(&["java.lang.Object", "java.io.Closeable", "java.lang.AutoCloseable"]),
        "java.io.Writer" => Some(&["java.lang.Object", "java.lang.Appendable", "java.io.Closeable", "java.io.Flushable", "java.lang.AutoCloseable"]),
        "java.io.PrintWriter" => Some(&["java.lang.Object", "java.io.Writer", "java.lang.Appendable", "java.io.Closeable", "java.io.Flushable", "java.lang.AutoCloseable"]),
        "java.io.Flushable" => Some(&[]),
        "java.io.FileInputStream" => Some(&["java.lang.Object", "java.io.InputStream", "java.io.Closeable", "java.lang.AutoCloseable"]),
        "java.lang.Character" => Some(&["java.lang.Object", "java.io.Serializable", "java.lang.Comparable", "java.lang.constant.Constable"]),
        _ => None,
    }
}
fn java_runtime_class_parents(name: &str) -> Vec<String> {
    if let Some(parents) = java_runtime_class_closed_native_ancestors(name) { return parents.iter().map(|parent|(*parent).to_owned()).collect(); }
    if let Some(parents) = java_provider_runtime_class_parents(name) { return parents; }
    if let Some(metadata) = java_synthetic_runtime_class_metadata(name) { return metadata.parents; }
    let parents: &[&str] = match name {
/* CLASS_PARENTS */
        _ => &[],
    };
    parents.iter().map(|parent| (*parent).to_owned()).collect()
}
fn java_runtime_class_ancestry_complete(name: &str) -> bool {
    if java_runtime_class_closed_native_ancestors(name).is_some() { return true; }
    if java_provider_runtime_class_parents(name).is_some() { return true; }
    if java_synthetic_runtime_class_metadata(name).is_some() { return true; }
    match name {
/* CLASS_COMPLETE */
        _ => false,
    }
}
fn java_runtime_class_is_assignable(target: &str,actual: &str) -> Result<bool,JavaException> {
    if target==actual { return Ok(true); }
    if java_runtime_class_primitive_code(target).is_some() || java_runtime_class_primitive_code(actual).is_some() {return Ok(false);}
    if target=="java.lang.Object" {return Ok(true);}
    if java_runtime_class_is_final(target) {return Ok(false);}
    if let Some(actual_component)=java_runtime_class_component(actual) {
        if matches!(target,"java.lang.Cloneable"|"java.io.Serializable") {return Ok(true);}
        return match java_runtime_class_component(target) {
            Some(component)=>java_runtime_class_is_assignable(&component,&actual_component),
            None=>Ok(false),
        };
    }
    if target.starts_with('[') {return Ok(false);}
    let mut pending=vec![actual.to_owned()];
    let mut visited=std::collections::HashSet::new();
    let mut incomplete=false;
    while let Some(current)=pending.pop() {
        if !visited.insert(current.clone()) {continue;}
        if current==target {return Ok(true);}
        if let Some(parents)=java_runtime_class_closed_native_ancestors(&current) {
            if parents.contains(&target) {return Ok(true);}
            continue; // Full transitive closure: no incomplete interface walk.
        }
        if let Some(parents)=java_provider_runtime_class_parents(&current) {
            if parents.iter().any(|parent|parent==target) {return Ok(true);}
            continue; // The selected provider exported its COMPLETE ancestry.
        }
        // Distinct source enum declarations cannot inherit from each other.
        // Stop at that proved boundary, including a constant-specific class's
        // declaring enum, without requiring a complete platform Enum ancestry.
        if java_runtime_class_enum_kind(target)==Some(true)
            && java_runtime_class_enum_kind(&current)==Some(true) {continue;}
        incomplete |= !java_runtime_class_ancestry_complete(&current);
        pending.extend(java_runtime_class_parents(&current));
    }
    if incomplete {Err(JavaException::new("UnsupportedOperationException",format!("Java class ancestry metadata is not registered for {actual} -> {target}")))}
    else {Ok(false)}
}
fn java_runtime_class_is_final(name: &str) -> bool {
    if java_synthetic_runtime_class_metadata(name).is_some() { return true; }
    match name {
/* CLASS_FINAL */
        _ => false,
    }
}
pub trait JavaClassArgument {
    fn java_class_argument_name(self) -> Result<String,JavaException>;
}
impl<T> JavaClassArgument for JavaClass<T> {
    fn java_class_argument_name(self)->Result<String,JavaException> {Ok(self.name)}
}
impl<T> JavaClassArgument for &JavaClass<T> {
    fn java_class_argument_name(self)->Result<String,JavaException> {Ok(self.name.clone())}
}
impl<T> JavaClassArgument for &mut JavaClass<T> {
    fn java_class_argument_name(self)->Result<String,JavaException> {Ok(self.name.clone())}
}
impl<C:JavaClassArgument> JavaClassArgument for Option<C> {
    fn java_class_argument_name(self)->Result<String,JavaException> {
        self.ok_or_else(||JavaException::new("NullPointerException","Java null class argument".to_string()))?.java_class_argument_name()
    }
}
