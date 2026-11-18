use super::*;
use crate::java_ir::{Expr,Member,Program};
const SOURCE:&str=r#"
interface F<T> { T get(); }
class Sites {
 static F<String> first = () -> "same";
 static F<String> second = () -> "same";
 static F<String> reference = Sites::value;
 static F<String> nested = () -> { F<String> inner = () -> "inner"; return inner.get(); };
 static String value() { return "same"; }
}
"#;
fn parsed(source:&str)->Program {
 let parsed=crate::parser::parse_java_source(source);
 assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);parsed.program
}
fn field<'a>(program:&'a Program,name:&str)->&'a Expr {
 program.types.iter().find(|ty|ty.name=="Sites").unwrap().members.iter().find_map(|member|match member {
  Member::Field(field)if field.name==name=>field.initializer.as_ref(),_=>None,
 }).unwrap()
}
fn origin(expr:&Expr)->&FunctionalExprOrigin {match expr {
 Expr::Lambda{origin,..}|Expr::MethodReference{origin,..}=>origin,_=>panic!("actual functional expression"),
}}
fn index(program:&Program)->&OriginalSyntaxIndex {
 program.types.iter().find(|ty|ty.name=="Sites").unwrap().members.iter().find_map(|member|match member {
  Member::Method(method)if method.name=="value"=>method.original_type_context.as_deref(),_=>None,
 }).unwrap()
}
#[test]
fn static_field_sites_and_method_reference_are_parser_owned_and_distinct() {
 let program=parsed(SOURCE);let index=index(&program);
 assert_eq!(index.functional_sites().len(),5,"includes nested lambda site");
 let first=origin(field(&program,"first"));let second=origin(field(&program,"second"));let reference=origin(field(&program,"reference"));
 for value in [first,second,reference] {assert!(value.matches_syntax(index));assert_eq!(value.original_site().unwrap().original_source(),SOURCE);}
 let a=first.original_site().unwrap();let b=second.original_site().unwrap();
 assert_eq!(a.kind(),FunctionalSiteKind::Lambda);assert_ne!(a,b);
 assert_ne!(a.runtime_class_key(),b.runtime_class_key(),"two identical bodies are different source classes");
 assert_eq!(reference.original_site().unwrap().kind(),FunctionalSiteKind::MethodReference);
 assert!(a.lexical_owners().iter().any(|owner|owner.starts_with("variable_declarator:first@")),"field initialization is an explicit lexical owner");
 assert_eq!(a.original_expression(),"() -> \"same\"");
 assert_eq!(a.runtime_class_key(),a.clone().runtime_class_key());
 let reparsed=parsed(SOURCE);
 assert_eq!(Some(a),origin(field(&reparsed,"first")).original_site(),"same immutable unit/site survives fresh parser allocation");
}
#[test]
fn synthetic_foreign_invalid_and_stale_ranges_cannot_acquire_syntax_site() {
 let program=parsed(SOURCE);let current_index=index(&program);let actual=origin(field(&program,"first"));
 let mut synthetic=FunctionalExprOrigin::default();synthetic.attach(current_index,FunctionalSiteKind::Lambda);
 assert!(synthetic.original_site().is_none());assert!(!synthetic.matches_syntax(current_index));
 let foreign=parsed(&format!("{SOURCE}\n// different original unit bytes\n"));
 assert!(!actual.matches_syntax(index(&foreign)));
 let mut copied_foreign=actual.clone();copied_foreign.attach(index(&foreign),FunctionalSiteKind::Lambda);
 assert!(copied_foreign.original_site().is_none());
 copied_foreign.attach(index(&foreign),FunctionalSiteKind::Lambda);assert!(copied_foreign.original_site().is_none(),"foreign reattachment cannot mint a fresh identity");
 assert_ne!(actual.original_site().unwrap().runtime_class_key(),origin(field(&foreign,"first")).original_site().unwrap().runtime_class_key());
 assert!(!actual.matches_syntax(&OriginalSyntaxIndex::default()));
 let span=actual.source_span().unwrap();let mut stale=actual.clone();stale.source_span=Some(Span::new(span.start()+1,span.end()));
 assert!(stale.original_site().is_none());stale.attach(current_index,FunctionalSiteKind::Lambda);assert!(stale.original_site().is_none());
 let mut wrong_kind=actual.clone();wrong_kind.attach(current_index,FunctionalSiteKind::MethodReference);assert!(wrong_kind.original_site().is_none());
}
#[test]
fn copied_site_is_only_syntax_identity_not_a_current_body_certificate() {
 let program=parsed(SOURCE);let mut changed=field(&program,"first").clone();
 let Expr::Lambda{body,..}=&mut changed else{panic!("parsed lambda")};
 *body=crate::java_ir::LambdaBody::Expr(Box::new(Expr::Literal(crate::java_ir::Literal::Int(7))));
 assert_eq!(origin(&changed).original_site(),origin(field(&program,"first")).original_site());
 assert!(origin(&changed).matches_syntax(index(&program)),"syntax identity deliberately does not inspect transformed bodies");
 assert_eq!(origin(&changed).original_site().unwrap().original_expression(),"() -> \"same\"");
}
