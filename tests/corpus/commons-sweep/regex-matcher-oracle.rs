fn native_text(value: &(impl JavaTextView + ?Sized))->String {String::from_utf16(value.java_text_view().units()).expect("native observer requires valid UTF16 text")}
// Thin native Pattern/Matcher observations. Translated source protocols and
// String helper contracts remain required parts of the full object gate.
fn observed<T>(tag:&str,value:Result<T,JavaException>,render:impl FnOnce(T)->String) {
    match value {
        Ok(value)=>println!("{tag}={}",render(value)),
        Err(error)=>println!("{tag}={}:{}",error.class_name().rsplit('.').next().unwrap(),native_text(error.message())),
    }
}
fn group_text(value:Option<JavaString>)->String {value.map(|value|native_text(&value)).unwrap_or_else(||"null".into())}
fn main() {
    let text=JavaString::fresh("(a)");let pattern=Pattern::compile(&text);
    println!("pattern-text={},{}",pattern.pattern().java_identity_eq(&text),pattern.to_string().java_identity_eq(&text));
    println!("pattern-alias={},{}",pattern==pattern.clone(),pattern==Pattern::compile(&text));
    let input=JavaString::fresh("a");let matcher=pattern.matcher(&input);let alias=matcher.clone();
    observed("before.group",matcher.group_zero_result(),group_text);
    observed("before.group-bad",matcher.group_index_result(9),group_text);
    observed("before.group-name",matcher.group_name_result("missing"),group_text);
    observed("before.group-null",matcher.group_name_result(None::<JavaString>),group_text);
    observed("before.start",matcher.start_result(),|value|value.to_string());
    observed("before.end-bad",matcher.end_index_result(9),|value|value.to_string());
    println!("first-find={}",matcher.find_result().unwrap());
    println!("capture-identity={},{}",matcher.group_zero_result().unwrap().unwrap().java_identity_eq(&input),matcher.group_index_result(1).unwrap().unwrap().java_identity_eq(&input));
    println!("alias-find={}",alias.find_result().unwrap());
    observed("failed.group",matcher.group_zero_result(),group_text);
    matcher.reset_result().unwrap();matcher.find_result().unwrap();
    observed("matched.group-bad",matcher.group_index_result(9),group_text);
    observed("matched.group-negative",matcher.group_index_result(-1),group_text);
    observed("matched.group-name",matcher.group_name_result("missing"),group_text);
    observed("matched.group-null",matcher.group_name_result(None::<JavaString>),group_text);
    observed("matched.start-bad",matcher.start_index_result(9),|value|value.to_string());
    observed("matched.end-negative",matcher.end_index_result(-1),|value|value.to_string());
    observed("bad-find-index",matcher.find_from_result(-1),|value|value.to_string());
    observed("after-bad-find.group",matcher.group_zero_result(),group_text);
    let absent=Pattern::compile("(a)?b").matcher("b");absent.find_result().unwrap();
    println!("absent={},{},{}",group_text(absent.group_index_result(1).unwrap()),absent.start_index_result(1).unwrap(),absent.end_index_result(1).unwrap());
    let middle=Pattern::compile("()").matcher(&input);middle.find_result().unwrap();
    println!("empty-capture-interned={}",middle.group_index_result(1).unwrap().unwrap().java_identity_eq(&JavaString::intern_literal("")));
    let empty=Pattern::compile("").matcher(&input);
    println!("empty-finds={},{},{}",empty.find_result().unwrap(),empty.find_result().unwrap(),empty.find_result().unwrap());
    observed("empty-failed.group",empty.group_zero_result(),group_text);
    observed("empty-failed.start",empty.start_result(),|value|value.to_string());
    let mixed=Pattern::compile("a").matcher("aba");
    println!("mixed={},{},{},{}",mixed.find_result().unwrap(),mixed.matches_result().unwrap(),mixed.find_result().unwrap(),mixed.start_result().unwrap());
    let live=StringBuilder::new_1("ab");let retry=Pattern::compile("a").matcher(live.clone());
    println!("retry-first={},{}",retry.find_result().unwrap(),retry.find_result().unwrap());live.set_char_at(1,JavaCodeUnit::from_u16(0x61));
    println!("retry-mutated={},{}",retry.find_result().unwrap(),retry.start_result().unwrap());
    let no_match=JavaString::fresh("abc");
    println!("matcher-no-match-identity={}",Pattern::compile("z").matcher(&no_match).replace_all_result("x").unwrap().java_identity_eq(&no_match));
    observed("compile-null",Pattern::compile_result(None::<JavaString>),|_|"unexpected pattern".into());
    observed("compile-null-badflags",Pattern::compile_result_2(None::<JavaString>,0x40000000),|_|"unexpected pattern".into());
    observed("compile-badflags",Pattern::compile_result_2("a",0x40000000),|_|"unexpected pattern".into());
    observed("matcher-null",pattern.matcher_result(None::<CharSequence>),|_|"unexpected matcher".into());
    let replacement=Pattern::compile("a").matcher("a");
    observed("replace-null",replacement.replace_all_result(None::<JavaString>),|value|native_text(&value));
    observed("replace-bad-group",replacement.replace_all_result("$9"),|value|native_text(&value));
    observed("replace-bad-dollar",replacement.replace_all_result("$"),|value|native_text(&value));
    observed("replace-first-null",replacement.replace_first_result(None::<JavaString>),|value|native_text(&value));
    observed("replace-first-null-nomatch",Pattern::compile("z").matcher(&no_match).replace_first_result(None::<JavaString>),|value|native_text(&value));
    observed("replace-all-null-nomatch",Pattern::compile("z").matcher(&no_match).replace_all_result(None::<JavaString>),|value|native_text(&value));
    observed("replace-digit-tail",Pattern::compile("(a)").matcher("a").replace_all_result("$12"),|value|native_text(&value));
    observed("replace-empty-name",replacement.replace_all_result("${}"),|value|native_text(&value));
    observed("replace-unclosed-name",replacement.replace_all_result("${name"),|value|native_text(&value));
    observed("replace-digit-name",replacement.replace_all_result("${1}"),|value|native_text(&value));
    observed("replace-named",Pattern::compile("(?<n>a)").matcher("a").replace_all_result("${n}${n}"),|value|native_text(&value));
    let raw=JavaString::from_units(vec![0xd800]);let changed=Pattern::compile("(.)").matcher(&raw).replace_all_result("$1$1").unwrap();
    println!("raw-replacement-units={}",changed.units().iter().map(|unit|format!("{unit:04x}")).collect::<String>());
    println!("matcher-alias={},{}",matcher.java_reference_identity()==alias.java_reference_identity(),matcher.java_reference_identity()==pattern.matcher(&input).java_reference_identity());

}
