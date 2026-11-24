use super::*;

fn field<'a>(owner: &'a TypeDecl, name: &str) -> &'a FieldDecl {
    owner.members.iter().find_map(|item| match item {
        Member::Field(field) if field.name == name => Some(field), _ => None,
    }).unwrap()
}
fn method<'a>(owner: &'a TypeDecl, name: &str) -> &'a MethodDecl {
    owner.members.iter().find_map(|item| match item {
        Member::Method(method) if method.name == name => Some(method), _ => None,
    }).unwrap()
}
fn bound(source: &str) -> Program {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let pending = bind_raw_units(&mut [(&mut parsed.program, source)]);
    assert!(pending.is_empty(), "{pending:?}; {source}");
    parsed.program
}
fn new_owners(body: &Block) -> Vec<String> {
    let mut owners = vec![];
    crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
        if let Expr::New { ty: JavaType::Named { name, .. }, .. } = expr { owners.push(name.clone()); }
    });
    owners
}

#[test]
fn explicit_url_import_qualifies_signatures_births_callbacks_and_static_initializers() {
    let source = r#"
import java.net.URL;
import java.net.URI;
interface Factory<T> { T make() throws Exception; }
class Host {
    URL value;
    URI sibling;
    Factory<URL[]> nested;
    Host(URL input) throws Exception { URL local = new URL("file:/constructor"); }
    URL copy(URL input) throws Exception { URL local = new URL("file:/copy"); return local; }
    static Factory<URL> callback() { return () -> new URL("file:/callback"); }
    static { try { URL local = new URL("file:/initializer"); } catch(java.net.MalformedURLException ignored) {} }
}
"#;
    let raw = crate::parser::parse_java_source(source).program;
    let program = bound(source);
    let host = &program.types[1];
    assert_eq!(host.source_names, raw.types[1].source_names);
    assert_eq!(field(host, "value").ty, nominal("java.net.URL".into()));
    assert_eq!(field(host, "sibling").ty, field(&raw.types[1], "sibling").ty, "unregistered sibling URI is unchanged");
    assert_eq!(field(host, "nested").ty, JavaType::Named { name: "Factory".into(), args: vec![JavaType::Array(Box::new(nominal("java.net.URL".into())))] });
    let copy = method(host, "copy");
    assert_eq!(copy.return_type, nominal("java.net.URL".into()));
    assert_eq!(copy.params[0].ty, copy.return_type);
    assert_eq!(new_owners(copy.body.as_ref().unwrap()), ["java.net.URL"]);
    assert!(matches!(&copy.body.as_ref().unwrap().statements[0], Stmt::VarDecl { ty, .. } if *ty == nominal("java.net.URL".into())));
    let constructor = host.members.iter().find_map(|item| match item { Member::Constructor(ctor) => Some(ctor), _ => None }).unwrap();
    assert_eq!(constructor.params[0].ty, nominal("java.net.URL".into()));
    assert_eq!(new_owners(constructor.body.as_ref().unwrap()), ["java.net.URL"]);
    assert_eq!(new_owners(method(host, "callback").body.as_ref().unwrap()), ["java.net.URL"]);
    assert_eq!(new_owners(&host.static_init_blocks[0].block), ["java.net.URL"]);
}

#[test]
fn source_url_and_explicit_native_url_keep_distinct_original_and_rust_names() {
    let source = "class URL { URL(String text){} } class Host { URL own; java.net.URL nativeValue; URL source(URL x){return new URL(\"abc\");} java.net.URL nativecopy(java.net.URL x) throws Exception {return new java.net.URL(\"file:/native\");} }";
    let program = bound(source);
    let host = &program.types[1];
    assert_eq!(field(host, "own").ty, nominal("URL".into()));
    assert_eq!(field(host, "native_value").ty, nominal("java.net.URL".into()));
    assert_eq!(new_owners(method(host, "source").body.as_ref().unwrap()), ["URL"]);
    assert_eq!(new_owners(method(host, "nativecopy").body.as_ref().unwrap()), ["java.net.URL"]);
    assert_eq!(crate::java_naming::rust_name_for_java_named_type("URL"), "URL");
    assert_eq!(crate::java_naming::rust_name_for_java_named_type("java.net.URL"), "JavaNetURL");
}

#[test]
fn foreign_url_import_and_url_binders_cannot_become_native() {
    let program = bound("import foreign.URL; class Host {URL value; URL copy(URL x){return new URL(\"x\");}}");
    assert_eq!(field(&program.types[0], "value").ty, nominal("foreign.URL".into()));
    assert_eq!(new_owners(method(&program.types[0], "copy").body.as_ref().unwrap()), ["foreign.URL"]);
    let program = bound("import java.net.URL; class Host<URL> {URL own; java.net.URL nativeValue; URL read(URL x){return x;} <URL> URL other(URL x){return x;}}");
    let host = &program.types[0];
    assert_eq!(field(host, "own").ty, nominal("URL".into()));
    assert_eq!(field(host, "native_value").ty, nominal("java.net.URL".into()));
    for name in ["read", "other"] {
        assert_eq!(method(host, name).return_type, nominal("URL".into()));
        assert_eq!(method(host, name).params[0].ty, nominal("URL".into()));
    }
}

#[test]
fn qualified_url_respects_original_source_java_prefix_and_value_receivers() {
    let source = "class Shadow { static class java {static class net {static class URL {}}} java.net.URL own;} class Host {java.net.URL nativeValue; Object read(Object URL){return URL.toString();}}";
    let raw = crate::parser::parse_java_source(source).program;
    let program = bound(source);
    let Member::Type(java) = &raw.types[0].members[0] else { panic!("java"); };
    let Member::Type(net) = &java.members[0] else { panic!("net"); };
    let Member::Type(url) = &net.members[0] else { panic!("URL"); };
    let binary = &url.source_names.as_ref().unwrap().binary;
    assert_ne!(binary, "java.net.URL");
    assert_eq!(field(&program.types[0], "own").ty, nominal(binary.clone()));
    assert_eq!(field(&program.types[1], "native_value").ty, nominal("java.net.URL".into()));
    let Stmt::Return(Some(Expr::Call {receiver: Some(receiver), ..})) = &method(&program.types[1], "read").body.as_ref().unwrap().statements[0] else { panic!("value receiver"); };
    assert!(matches!(receiver.as_ref(), Expr::Var(name, _) if name == "URL"));
}

#[test]
fn java_net_wildcard_is_not_a_singleton_package_census() {
    for source in [
        "import java.net.*; class Host {URL value;}",
        "import java.net.*; import foreign.*; class Host {URL value;}",
        "class Host<java> {java.net.URL value;}",
    ] {
        let mut parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let pending = bind_raw_units(&mut [(&mut parsed.program, source)]);
        assert!(!pending.is_empty(), "unknown original namespace must remain Pending: {source}");
        assert_ne!(field(&parsed.program.types[0], "value").ty, nominal("java.net.URL".into()));
    }
}

#[test]
fn selected_classloader_resource_effect_publishes_canonical_java_url() {
    let effect = crate::external_packs::java_platform_api_effect_for_receiver_with_arity(
        "java.lang.ClassLoader", "getSystemResource", Some(1),
    ).expect("native modeled resource descriptor");
    assert_eq!(effect.return_type, Some(nominal("java.net.URL".into())));
}
