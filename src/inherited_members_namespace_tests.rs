//! Source ancestor identity cannot be selected by a shared leaf name.
use super::*;
fn parsed(source:&str)->Program {
    let parsed=crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
    parsed.program
}
#[test]
fn qualified_native_and_foreign_ancestors_never_select_same_leaf_source(){
    let program=parsed("package org.apache.commons.cli; class ParseException extends Exception {int getErrorOffset(){return 73;}} class NativeParseSubclass extends java.text.ParseException {NativeParseSubclass(String message,int offset){super(message,offset);}} class Foreign extends vendor.ParseException {}");
    for parent in ["java.text.ParseException","vendor.ParseException"] {
        assert!(find_type_decl_for_owner_context(&program,"org.apache.commons.cli.NativeParseSubclass",parent).is_none(),"{parent}");
        assert!(find_unique_type_decl_for_owner_context_in_programs(&[&program],"org.apache.commons.cli.NativeParseSubclass",parent).is_none(),"{parent}");
    }
    for name in ["NativeParseSubclass","Foreign"] {
        let child=program.types.iter().find(|ty|ty.name==name).unwrap();
        let inherited=inherited_instance_method_refs_for_type(child,&program);
        assert!(inherited.iter().all(|method|method.method().name!="getErrorOffset"),"the SOURCE return73 body must never materialize in {name}: {inherited:?}");
    }
}
#[test]
fn actual_source_canonical_and_binary_names_resolve_exact_declarations(){
    let program=parsed("package sample; class Outer {static class Base {int value(){return 19;}}} class Child extends sample.Outer.Base {}");
    for name in ["sample.Outer.Base","sample.Outer$Base"] {
        let selected=find_type_decl_for_owner_context(&program,"sample.Child",name).unwrap();
        assert_eq!(selected.name,"Base");
        let selected_multi=find_unique_type_decl_for_owner_context_in_programs(&[&program],"sample.Child",name).unwrap();
        assert!(std::ptr::eq(selected,selected_multi));
    }
    let child=program.types.iter().find(|ty|ty.name=="Child").unwrap();
    let inherited=inherited_instance_method_refs_for_type(child,&program);
    assert_eq!(inherited.iter().filter(|method|method.method().name=="value").count(),1);
}
#[test]
fn relative_nested_aliases_require_actual_source_scope(){
    let program=parsed("package sample; class Outer {static class Base {}} class Child extends Outer.Base {}");
    for query in ["Outer.Base","Outer$Base"] {
        assert_eq!(find_type_decl_for_owner_context(&program,"sample.Child",query).unwrap().name,"Base");
        assert!(find_type_decl_for_owner_context(&program,"foreign.Child",query).is_none());
    }
    let nested=parsed("package sample; class Outer {static class Nest {static class Base {}} static class Child extends Nest.Base {}}");
    assert_eq!(find_type_decl_for_owner_context(&nested,"sample.Outer.Child","Nest.Base").unwrap().name,"Base");
}
#[test]
fn same_package_and_bare_unique_resolution_preserve_their_existing_priority(){
    let mut program=parsed("class Base {} class Child extends Base {}");
    program.types[0].name="one.Base".into();program.types[1].name="one.Child".into();
    assert_eq!(find_type_decl_for_owner_context(&program,"one.Child","Base").unwrap().name,"one.Base");
    assert_eq!(find_type_decl_for_owner_context(&program,"foreign.Child","Base").unwrap().name,"one.Base");
    let mut other=program.types[0].clone();other.name="two.Base".into();program.types.push(other);
    assert_eq!(find_type_decl_for_owner_context(&program,"one.Child","Base").unwrap().name,"one.Base");
    assert!(find_type_decl_for_owner_context(&program,"foreign.Child","Base").is_none());
}
#[test]
fn prepared_source_names_survive_emitted_aliases_and_explicit_outer_import(){
    let mut program=parsed("package client; import origin.Outer; class Outer {static class Base {}} class Child extends Outer.Base {}");
    let outer=&mut program.types[0];
    outer.source_names=Some(crate::java_ir::SourceTypeNames{canonical:"origin.Outer".into(),binary:"origin.Outer".into(),original_declaration:None});
    let Member::Type(base)=&mut outer.members[0] else{panic!("nested base")};
    base.source_names=Some(crate::java_ir::SourceTypeNames{canonical:"origin.Outer.Base".into(),binary:"origin.Outer$Base".into(),original_declaration:None});
    base.name="origin_Outer_Base".into();
    for query in ["origin.Outer.Base","origin.Outer$Base","Outer.Base"] {
        assert_eq!(find_type_decl_for_owner_context(&program,"client.Child",query).unwrap().name,"origin_Outer_Base");
    }
}
#[test]
fn duplicate_qualified_identity_is_ambiguous_even_when_another_program_has_a_candidate(){
    let mut ambiguous=parsed("package sample; class Base {}");
    ambiguous.types.push(ambiguous.types[0].clone());
    assert!(find_type_decl_for_owner_context(&ambiguous,"sample.Child","sample.Base").is_none());
    let other=parsed("package sample; class Base {}");
    assert!(find_unique_type_decl_for_owner_context_in_programs(&[&ambiguous,&other],"sample.Child","sample.Base").is_none());
}
#[test]
fn ownerless_same_unit_nested_lookup_retains_proved_package_alias(){
    let program=parsed("package sample; class Outer {static class Base {}}");
    assert_eq!(find_type_decl(&program,"Outer.Base").unwrap().name,"Base");
    assert!(find_type_decl(&program,"foreign.Outer.Base").is_none());
}
#[test]
fn multi_program_nested_import_uses_owner_imports_not_target_imports(){
    let owner=parsed("package client; import origin.Outer; class Child extends Outer.Base {}");
    let target=parsed("package origin; class Outer {static class Base {}}");
    let selected=find_unique_type_decl_for_owner_context_in_programs(&[&owner,&target],"client.Child","Outer.Base").unwrap();
    assert_eq!(selected.name,"Base");
    for query in ["foreign.Outer.Base","foreign.Base","java.text.ParseException"] {
        assert!(find_unique_type_decl_for_owner_context_in_programs(&[&owner,&target],"client.Child",query).is_none(),"{query}");
    }
    let unrelated=parsed("package client; class Other extends Outer.Base {}");
    assert!(find_unique_type_decl_for_owner_context_in_programs(&[&unrelated,&target],"client.Other","Outer.Base").is_none());
}
#[test]
fn multi_program_member_type_import_expands_only_its_exact_qualified_prefix(){
    let owner=parsed("package client; import origin.Outer.Inner; class Child extends Inner.Deep {}");
    let target=parsed("package origin; class Outer {static class Inner {static class Deep {}}}");
    assert_eq!(find_unique_type_decl_for_owner_context_in_programs(&[&owner,&target],"client.Child","Inner.Deep").unwrap().name,"Deep");
    let foreign=parsed("package client; import foreign.Outer.Inner; class Child extends Inner.Deep {}");
    assert!(find_unique_type_decl_for_owner_context_in_programs(&[&foreign,&target],"client.Child","Inner.Deep").is_none());
    let wildcard=parsed("package client; import origin.Outer.*; class Child extends Inner.Deep {}");
    assert_eq!(find_unique_type_decl_for_owner_context_in_programs(&[&wildcard,&target],"client.Child","Inner.Deep").unwrap().name,"Deep");
}
#[test]
fn ambiguous_bare_owner_cannot_lend_one_programs_import_to_nested_lookup(){
    let left=parsed("package left; import origin.Outer; class Child {}");
    let right=parsed("package right; class Child {}");
    let target=parsed("package origin; class Outer {static class Base {}}");
    assert!(find_unique_type_decl_for_owner_context_in_programs(&[&left,&right,&target],"Child","Outer.Base").is_none());
    assert!(find_unique_type_decl_for_owner_context_in_programs(&[&left,&right,&target],"Child","origin.Outer.Base").is_some(),"exact SOURCE identity does not depend on an ambiguous caller's import");
}
#[test]
fn named_package_import_never_selects_inaccessible_default_package_same_leaf_in_either_order(){
    let owner=parsed("package client; import origin.Outer; class Child extends Outer.Base {}");
    let origin=parsed("package origin; public class Outer {public static class Base {int value(){return 19;}}}");
    let default=parsed("public class Outer {public static class Base {int value(){return 73;}}}");
    for programs in [[&owner,&origin,&default],[&owner,&default,&origin]] {
        let selected=find_unique_type_decl_for_owner_context_in_programs(&programs,"client.Child","Outer.Base").unwrap();
        let Member::Type(expected)=&origin.types[0].members[0] else{panic!("nested base")};
        assert!(std::ptr::eq(selected,expected));
    }
    assert!(find_type_decl_for_owner_context(&default,"client.Child","Outer.Base").is_none());
    assert!(find_type_decl_for_owner_context(&default,"DefaultChild","Outer.Base").is_some());
}
#[test]
fn ambiguous_bare_nested_owner_fails_closed_but_canonical_owner_keeps_enclosing_scope(){
    let program=parsed("class Left {static class Nest {static class Base {int value(){return 1;}}} static class Child extends Nest.Base {}} class Right {static class Nest {static class Base {int value(){return 2;}}} static class Child extends Nest.Base {}}");
    assert!(find_type_decl_for_owner_context(&program,"Child","Nest.Base").is_none());
    for owner in ["Left.Child","Right.Child"] {
        assert!(find_type_decl_for_owner_context(&program,owner,"Nest.Base").is_some(),"{owner}");
    }
}
#[test]
fn finite_package_and_member_wildcard_expansions_preserve_exact_source_identity_and_ambiguity(){
    let package=parsed("package client; import origin.*; class Child extends Outer.Inner.Deep {}");
    let target=parsed("package origin; public class Outer {public static class Inner {public static class Deep {}}}");
    assert!(find_unique_type_decl_for_owner_context_in_programs(&[&package,&target],"client.Child","Outer.Inner.Deep").is_some());
    let member=parsed("package client; import origin.Outer.*; import other.Outer.*; class Child extends Inner.Deep {}");
    let other=parsed("package other; public class Outer {public static class Inner {public static class Deep {}}}");
    for programs in [[&member,&target,&other],[&member,&other,&target]] {
        assert!(find_unique_type_decl_for_owner_context_in_programs(&programs,"client.Child","Inner.Deep").is_none());
    }
}
#[test]
fn nearer_enclosing_source_type_beats_same_package_type_with_same_nested_suffix(){
    let program=parsed("package sample; class Nest {static class Base {}} class Outer {static class Nest {static class Base {}} static class Child extends Nest.Base {}}");
    let selected=find_type_decl_for_owner_context(&program,"sample.Outer.Child","Nest.Base").unwrap();
    let Member::Type(nest)=&program.types[1].members[0] else{panic!("nested nest")};
    let Member::Type(expected)=&nest.members[0] else{panic!("nested base")};
    assert!(std::ptr::eq(selected,expected));
}
#[test]
fn nested_owner_binary_identity_stays_distinct_across_same_package_source_units(){
    let left=parsed("package sample; class Left {static class Nest {static class Base {}} static class Child extends Nest.Base {}}");
    let right=parsed("package sample; class Right {static class Nest {static class Base {}} static class Child extends Nest.Base {}}");
    for programs in [[&left,&right],[&right,&left]] {
        assert!(find_unique_type_decl_for_owner_context_in_programs(&programs,"Child","Nest.Base").is_none(),"sample.Left$Child and sample.Right$Child cannot lend one another's enclosing TYPE scope");
        let selected=find_unique_type_decl_for_owner_context_in_programs(&programs,"sample.Right.Child","Nest.Base").unwrap();
        let Member::Type(nest)=&right.types[0].members[0] else{panic!("right nest")};
        let Member::Type(expected)=&nest.members[0] else{panic!("right base")};
        assert!(std::ptr::eq(selected,expected));
    }
}
