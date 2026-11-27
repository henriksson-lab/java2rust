use super::*;
use crate::original_java_authority::{OriginalJavaTypeSelection as T, OriginalSelectedTypeOrigin as O};
fn component(origin: O) -> T {
    T::Declared { binary_name:"java.io.File".into(), module:"java.base".into(), origin,
        enclosing:None, arguments:vec![] }
}
#[test]
fn array_literal_token_is_distinct_from_declared_member_and_allocation_authority() {
    let array=T::Array(Box::new(component(O::Class)));
    let token=ClassKey::from_jdk_array_literal_selection(&array,"[Ljava/io/File;").unwrap();
    assert_eq!(token.descriptor(),"[Ljava/io/File;");
    assert_eq!(token.module(),"java.base");
    assert_eq!(token.array_literal_lookup_name(),Some("[Ljava.io.File;"));
    assert!(token.binary_name().is_none());
    assert!(token.source_owner().is_none() && token.compiler_helper().is_none());
    assert_eq!(token.require_declared_owner().unwrap_err().code(),"jvm_class_role");
    assert!(ClassKey::platform("java.io.File","java.base").require_declared_owner().is_ok());
}
#[test]
fn array_literal_graph_cannot_be_replaced_by_spelling_rank_or_source_shadow() {
    let graph=T::Array(Box::new(component(O::Class)));
    for descriptor in ["Ljava/io/File;","[[Ljava/io/File;","[Ljava/lang/String;","[I"] {
        assert!(ClassKey::from_jdk_array_literal_selection(&graph,descriptor).is_err());
    }
    assert!(ClassKey::from_jdk_array_literal_selection(&T::Array(Box::new(component(O::Source))),"[Ljava/io/File;").is_err());
    let mut rank=component(O::Class);
    for _ in 0..256 {rank=T::Array(Box::new(rank));}
    assert!(ClassKey::from_jdk_array_literal_selection(&rank,&format!("{}Ljava/io/File;","[".repeat(256))).is_err());
}
