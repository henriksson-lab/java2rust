//! Focused drafts; original JDK/TYPE analysis is real when later executed.
use super::*;
use super::cross_unit_anonymous_census_contracts::{owned_units,bind,lift,lifted};
use crate::original_java_authority::OriginalTypeUnitRole as Role;
const MARKER:&str=include_str!("../../tests/fixtures/RngLambdaRandomProviderState.java");
const CLIENT:&str=r#"package acceptance;
import org.apache.commons.rng.RandomProviderState;
class Client {
    static class Source { void restoreState(RandomProviderState value) {} }
    static void error(String label,Runnable action) {}
    static void check(Source source) {
        error("state.invalid", () -> source.restoreState(new RandomProviderState() {}));
    }
}"#;

#[test]
fn exact_rng_error_lambda_marker_keeps_site_inventory_and_private_constructor() {
    let inputs=[("org/apache/commons/rng/RandomProviderState.java",MARKER),("acceptance/Client.java",CLIENT)];
    let texts=[MARKER,CLIENT];let(root,mut programs,context)=owned_units(&inputs);
    let receipt=bind(&mut programs,&texts);
    let before=programs.clone();
    let report=lift(&mut programs,&texts,&[Role::Context,Role::Primary],&receipt,Some(&context)).unwrap();
    assert_eq!(report.lifted,1);assert_eq!(report.pending,0);
    let ready=lifted(&programs);assert_eq!(ready.len(),1);
    let ty=ready[0];let origin=ty.compiler_anonymous_origin.as_ref().unwrap();
    assert_eq!(ty.implements,vec!["org.apache.commons.rng.RandomProviderState"]);
    assert!(origin.original_members.is_empty());assert!(origin.current_type_matches(ty));
    assert!(matches!(ty.members.as_slice(),[Member::Constructor(ctor)]
        if ctor.modifiers==vec![Modifier::Private] && ctor.params.is_empty()
        && ctor.body.as_ref().is_some_and(|body|body.statements.is_empty())));
    assert!(origin.original().enclosing_callable().is_some());
    assert_eq!(origin.original().original_construction(),"new RandomProviderState() {}");
    let mut inside_lambda=0;
    crate::semantic_analysis::walk_program_exprs(&programs[1],&mut |expr| {
        if let Expr::Lambda{body:LambdaBody::Expr(body),..}=expr {
            crate::semantic_analysis::walk_expr(body,&mut |expr| {
                if matches!(crate::call_plan::NewConstructionKind::for_expression(expr),
                    crate::call_plan::NewConstructionKind::Lifted{..}) {inside_lambda+=1;}
            });
        }
    });
    assert_eq!(inside_lambda,1,"constructor remains inside the original lambda");
    let mut changed=ty.clone();
    let Member::Constructor(ctor)=&mut changed.members[0] else{panic!()};ctor.modifiers.clear();
    assert!(!origin.current_type_matches(&changed));
    // The same owned universe does not upgrade the legacy helper's scope.
    let mut legacy=before[1].clone();legacy.types.extend(before[0].types.clone());
    let legacy_before=legacy.clone();
    let mut legacy_types=Vec::new();all_types(&legacy.types,&mut legacy_types);
    assert!(interface_for(&legacy_types,origin.verified.base_descriptor()).is_some(),
        "legacy negative has the same actual selected source marker inventory");
    assert_eq!(lift_stateless_anonymous(&mut legacy,Some(&context)).lifted,0);
    assert_eq!(legacy,legacy_before);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn lambda_parameter_and_local_shadow_static_field_but_empty_object_has_no_capture() {
    let source=r#"interface Marker {} interface Value { int value(); }
        class Shadow {
            static int n=7;
            static java.util.function.IntFunction<Value> parameter(){
                return n -> new Value(){public int value(){return n;}};
            }
            static java.util.function.Supplier<Value> local(){
                return () -> {int n=3;return new Value(){public int value(){return n;}};};
            }
            static java.util.function.Supplier<Marker> empty(int source){
                return () -> {int n=source;return new Marker(){};};
            }
            static java.util.function.Supplier<Value> actualStatic(){
                return () -> new Value(){public int value(){return n;}};
            }
        }"#;
    let(root,mut programs,context)=owned_units(&[("Shadow.java",source)]);
    let receipt=bind(&mut programs,&[source]);
    let report=lift(&mut programs,&[source],&[Role::Primary],&receipt,Some(&context)).unwrap();
    assert_eq!((report.lifted,report.pending),(2,2));
    let ready=lifted(&programs);
    assert_eq!(ready.iter().filter(|ty|ty.compiler_anonymous_origin.as_ref().unwrap().original_members.is_empty()).count(),1);
    let real_static=ready.iter().find(|ty|!ty.compiler_anonymous_origin.as_ref().unwrap().original_members.is_empty()).unwrap();
    assert_eq!(real_static.compiler_anonymous_origin.as_ref().unwrap().lexical_static_fields()[0].name(),"n");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn checked_lambda_root_rejects_stale_frame_and_summary_trait_before_mutation() {
    let inputs=[("org/apache/commons/rng/RandomProviderState.java",MARKER),("acceptance/Client.java",CLIENT)];
    let texts=[MARKER,CLIENT];let(root,mut programs,context)=owned_units(&inputs);
    let receipt=bind(&mut programs,&texts);let original=programs.clone();
    let mut stale=original.clone();
    let method=stale[1].types[0].members.iter_mut().find_map(|member|match member {
        Member::Method(method) if method.name=="check"=>Some(method),_=>None,
    }).unwrap();method.modifiers.clear();
    let before=stale.clone();
    assert!(lift(&mut stale,&texts,&[Role::Context,Role::Primary],&receipt,Some(&context)).is_err());
    assert_eq!(stale,before);
    let mut moved=original.clone();
    let method=moved[1].types[0].members.iter_mut().find_map(|member|match member {
        Member::Method(method) if method.name=="check"=>Some(method),_=>None,
    }).unwrap();
    let duplicate=method.body.as_ref().unwrap().statements[0].clone();
    method.body.as_mut().unwrap().statements.push(duplicate);
    let before=moved.clone();
    assert!(lift(&mut moved,&texts,&[Role::Context,Role::Primary],&receipt,Some(&context)).is_err());
    assert_eq!(moved,before,"copied origin cannot change the immutable lambda/member frame");
    let mut summary=original.clone();
    let report=lift(&mut summary,&texts,&[Role::Summary,Role::Primary],&receipt,Some(&context)).unwrap();
    assert_eq!(report.lifted,0);assert_eq!(report.pending,1);
    let mut missing=vec![original[1].clone()];let before=missing.clone();
    assert!(lift(&mut missing,&[CLIENT],&[Role::Primary],&receipt,Some(&context)).is_err());
    assert_eq!(missing,before);
    std::fs::remove_dir_all(root).unwrap();
}

// These tests acquire the whole checked root FIRST, then query its private
// inner frames directly. A rejection here cannot be an outer stale-receipt
// failure, and no mutated Program is submitted as a new source authority.
#[test]
fn checked_inner_frames_keep_nested_siblings_sites_and_foreign_members_separate() {
    use super::lambda_frames::BoundAnonymousLiftRoot;
    const SOURCE:&str=r#"interface Marker {}
        class Frames {
            static java.util.function.Supplier<java.util.function.Supplier<Marker>> nested() {
                return () -> () -> new Marker() {};
            }
            static java.util.function.Supplier<Marker> siblings(boolean first) {
                return first ? () -> new Marker() {} : () -> new Marker() {};
            }
            static java.util.function.Supplier<Marker> foreign() { return () -> new Marker() {}; }
        }"#;
    let(root,mut programs,_context)=owned_units(&[("Frames.java",SOURCE)]);
    let receipt=bind(&mut programs,&[SOURCE]);
    let checked=BoundAnonymousLiftRoot::checked(&[(&programs[0],SOURCE,Role::Primary)],&receipt)
        .expect("actual complete checked root before any mutation");
    let owner=programs[0].types.iter().find(|owner|owner.name=="Frames").unwrap();
    let member=|name:&str|owner.members.iter().find(|member|matches!(member,Member::Method(method)if method.name==name)).unwrap();
    fn lambdas(member:&Member)->Vec<Expr> {
        let mut result=Vec::new();let mut member=member.clone();
        let Member::Method(method)=&mut member else{panic!()};
        walk_block_exprs(method.body.as_mut().unwrap(),&mut |expr| {
            fn visit(expr:&mut Expr,out:&mut Vec<Expr>) {
                if matches!(expr,Expr::Lambda{..}) {
                    out.push(expr.clone());
                    match expr {
                        Expr::Lambda{body:LambdaBody::Expr(body),..}=>visit(body,out),
                        Expr::Lambda{body:LambdaBody::Block(body),..}=>walk_block_exprs(body,&mut |child|visit(child,out)),
                        _=>unreachable!(),
                    }
                    return;
                }
                walk_expr_children(expr,&mut |child|visit(child,out));
            }
            visit(expr,&mut result);
        });result
    }
    fn site(lambda:&Expr)->OriginalAnonymousClassId {
        let mut sites=Vec::new();
        crate::semantic_analysis::walk_expr(lambda,&mut |expr|{
            if let Expr::New{origin,body:Some(_),..}=expr {
                sites.push(origin.anonymous_class().expect("actual original New site").clone());
            }
        });
        assert_eq!(sites.len(),1);sites.remove(0)
    }
    let nested=member("nested");let nested_lambdas=lambdas(nested);assert_eq!(nested_lambdas.len(),2);
    let nested_member=checked.member_frame(owner,nested).expect("exact current owner/member frame");
    let outer=nested_member.enter_lambda(&nested_lambdas[0]).expect("outer exact frame");
    assert!(nested_member.enter_lambda(&nested_lambdas[1]).is_none(),"inner lambda cannot skip its actual ancestor");
    let inner=outer.enter_lambda(&nested_lambdas[1]).expect("actual nested child frame");
    let inner_site=site(&nested_lambdas[1]);
    assert!(inner.permits_site(&inner_site));
    assert!(!outer.permits_site(&inner_site),"outer lambda cannot borrow a nested child's New site");
    assert!(inner.enter_lambda(&nested_lambdas[0]).is_none(),"wrong ancestor cannot be replayed below its child");

    let siblings=member("siblings");let sibling_lambdas=lambdas(siblings);assert_eq!(sibling_lambdas.len(),2);
    let sibling_member=checked.member_frame(owner,siblings).unwrap();
    let first=sibling_member.enter_lambda(&sibling_lambdas[0]).expect("first original sibling");
    let second=sibling_member.enter_lambda(&sibling_lambdas[1]).expect("second original sibling");
    let first_site=site(&sibling_lambdas[0]);let second_site=site(&sibling_lambdas[1]);
    assert_ne!(first_site,second_site,"actual source IDs, never ordinal pairing");
    assert!(first.permits_site(&first_site));assert!(second.permits_site(&second_site));
    assert!(!first.permits_site(&second_site));assert!(!second.permits_site(&first_site));
    assert!(first.enter_lambda(&sibling_lambdas[1]).is_none(),"a sibling is not a child");
    // A controlled preparation mutation of one sibling must neither grant its
    // changed frame nor invalidate a different exact snapshot already checked.
    let mut changed=sibling_lambdas[0].clone();
    let Expr::Lambda{body,..}=&mut changed else{panic!()};
    *body=LambdaBody::Expr(Box::new(Expr::Literal(crate::java_ir::Literal::Null)));
    assert!(sibling_member.enter_lambda(&changed).is_none());
    assert!(sibling_member.enter_lambda(&sibling_lambdas[1]).unwrap().permits_site(&second_site));
    let foreign_member=checked.member_frame(owner,member("foreign")).unwrap();
    assert!(foreign_member.enter_lambda(&sibling_lambdas[0]).is_none(),"equal-looking lambda from another callable has no authority");
    assert!(nested_member.enter_lambda(&sibling_lambdas[0]).is_none(),"foreign callable cannot supply a frame");
    let other_owner=&programs[0].types[0];
    assert!(checked.member_frame(other_owner,siblings).is_none(),"foreign declaring owner cannot borrow a member");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn checked_inner_frame_rejects_identical_sibling_lambda_snapshots_without_stale_census() {
    use super::lambda_frames::BoundAnonymousLiftRoot;
    const SOURCE:&str=r#"class EqualFrames {
        static void check() {
            java.util.function.IntSupplier first=()->1;
            java.util.function.IntSupplier second=()->1;
        }
    }"#;
    let(root,mut programs,_context)=owned_units(&[("EqualFrames.java",SOURCE)]);
    let receipt=bind(&mut programs,&[SOURCE]);
    let checked=BoundAnonymousLiftRoot::checked(&[(&programs[0],SOURCE,Role::Primary)],&receipt)
        .expect("unchanged complete checked root succeeds");
    let owner=&programs[0].types[0];
    let member=owner.members.iter().find(|member|matches!(member,Member::Method(method)if method.name=="check")).unwrap();
    let frame=checked.member_frame(owner,member).expect("exact unchanged member succeeds");
    let Member::Method(method)=member else{panic!()};
    let lambdas=method.body.as_ref().unwrap().statements.iter().map(|stmt|match stmt {
        Stmt::VarDecl{initializer:Some(lambda),..} if matches!(lambda,Expr::Lambda{..})=>lambda,
        _=>panic!("actual two original sibling initializers"),
    }).collect::<Vec<_>>();
    assert_eq!(lambdas.len(),2);assert_eq!(lambdas[0],lambdas[1],"fixture genuinely reaches full-Expr ambiguity inside a valid frame");
    assert!(frame.enter_lambda(lambdas[0]).is_none());
    assert!(frame.enter_lambda(lambdas[1]).is_none(),"cannot select first by traversal order");
    std::fs::remove_dir_all(root).unwrap();
}
