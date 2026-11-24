//! Syntax inventory tests do not fabricate the planner's body certificate.
use super::*;
use crate::java_ir::{Member, MethodDecl};
fn method<'a>(owner: &'a crate::java_ir::TypeDecl, name: &str) -> &'a MethodDecl {
    owner
        .members
        .iter()
        .find_map(|member| {
            if let Member::Method(method) = member {
                (method.name == name).then_some(method)
            } else {
                None
            }
        })
        .unwrap()
}
#[test]
fn field_boundary_keeps_actual_original_rhs_and_ast_target() {
    let parsed = crate::parser::parse_java_source(
        "class C {java.util.List<String> values=new java.util.ArrayList<>();}",
    );
    assert!(!parsed.diagnostics.has_errors());
    let Member::Field(field) = &parsed.program.types[0].members[0] else {
        panic!()
    };
    let value = field.initializer.as_ref().unwrap();
    let sites = inventory(BodyFragment::FieldRhs { field, value });
    assert_eq!(sites.len(), 1);
    assert!(sites[0].matches(value, &field.ty));
    assert!(!sites[0].matches(&value.clone(), &field.ty));
    assert!(!sites[0].matches(
        value,
        &JavaType::Named {
            name: "Other".into(),
            args: vec![]
        }
    ));
    assert!(
        matches!(&sites[0].target,JavaType::Named{name,args}if name=="java.util.List"&&args==&vec![JavaType::String])
    );
}
#[test]
fn method_return_boundaries_follow_control_but_not_deferred_bodies() {
    let parsed = crate::parser::parse_java_source(
        "class C {Object f(boolean yes){Runnable ignored=()->{return;};if(yes){return null;}while(yes){return new Object();}return this;}void g(){return;}int h(){return 1;}}",
    );
    assert!(!parsed.diagnostics.has_errors());
    let owner = &parsed.program.types[0];
    let f = method(owner, "f");
    let sites = inventory(BodyFragment::Method(f));
    assert_eq!(sites.len(), 3);
    for site in &sites {
        assert_eq!(site.target, f.return_type);
        assert!(site.matches(site.expression, &f.return_type));
        assert!(!site.matches(&site.expression.clone(), &f.return_type));
    }
    assert!(inventory(BodyFragment::Method(method(owner, "g"))).is_empty());
    assert!(inventory(BodyFragment::Method(method(owner, "h"))).is_empty());
}
#[test]
fn nullable_storage_match_does_not_accept_other_logical_types() {
    let target = JavaType::Named {
        name: "java.util.List".into(),
        args: vec![JavaType::String],
    };
    assert!(same_target(
        &target,
        &JavaType::Nullable(Box::new(target.clone()))
    ));
    assert!(!same_target(
        &target,
        &JavaType::Named {
            name: "java.util.List".into(),
            args: vec![JavaType::Named {
                name: "java.lang.Object".into(),
                args: vec![]
            }]
        }
    ));
    assert!(!java_reference(&JavaType::Unknown(
        "not-an-attributed-reference".into()
    )));
    assert!(!java_reference(&JavaType::Primitive(
        crate::java_ir::PrimitiveType::Int
    )));
}
#[test]
fn header_domain_validation_rejects_native_payloads_and_borrowed_views() {
    let mut reference = RustSlotShape::conservative(JavaType::String);
    reference.dispatch = DispatchShape::JvmReference;
    reference.ownership = OwnershipShape::Owned;
    reference.borrow_target = BorrowTarget::Carrier;
    reference.view = ViewShape::Native;
    assert!(canonical_header(&reference));
    let mut native = reference.clone();
    native.dispatch = DispatchShape::Concrete;
    assert!(!canonical_header(&native));
    let mut borrowed = reference.clone();
    borrowed.ownership = OwnershipShape::SharedBorrow;
    assert!(!canonical_header(&borrowed));
    reference.view = ViewShape::Slice;
    assert!(!canonical_header(&reference));
}
