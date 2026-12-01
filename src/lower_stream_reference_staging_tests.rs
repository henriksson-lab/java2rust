use super::*;

fn block(text: &str, open: usize) -> &str {
    let mut depth=1;
    for (offset,ch) in text[open+1..].char_indices() {
        match ch {'{'=>depth+=1,'}'=>depth-=1,_=>{}}
        if depth==0 {return &text[open+1..open+1+offset];}
    }
    panic!("unclosed Rust owner/method");
}
fn method<'a>(rust:&'a str, owner:&str, name:&str)->&'a str {
    let marker=format!("impl {owner} {{");let mut bodies=vec![];
    for (at,_) in rust.match_indices(&marker) {
        let implementation=block(rust,at+marker.len()-1);let marker=format!("fn {name}");
        for (at,_) in implementation.match_indices(&marker) {
            let tail=&implementation[at+marker.len()..];
            if !tail.starts_with('(')&&!tail.starts_with('<'){continue;}
            let open=at+marker.len()+tail.find('{').unwrap();bodies.push(block(implementation,open));
        }
    }
    assert_eq!(bodies.len(),1,"actual source owner/method {owner}::{name}");bodies[0]
}
#[test]
fn unchanged_comparator_reuse_fixture_stages_borrows_and_actual_shared_headers() {
    let output=crate::translate_source(include_str!("../tests/fixtures/StreamComparatorExtremumProbe.java"));
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let run=method(&output.rust,"StreamComparatorExtremumProbe","run");
    assert!(!run.contains("__java_stream_source_before_comparator = empty;"),"plain local must not move: {run}");
    assert!(!run.contains("Clone::clone(&empty)"),"source elements must not be cloned: {run}");
    assert!(run.contains("__java_stream_source_before_comparator = &empty"),"plain Vec retains a stable source borrow: {run}");
    assert!(!run.contains("__java_selected_comparator = nulls_first;"),"stored callback header must remain usable: {run}");
    assert!(run.contains("<Comparator<")&&run.contains("as std::clone::Clone>::clone"),"actual selected callback header copy: {run}");
    assert!(!run.contains("__java_stream_source_before_comparator = once;"),"copy stream control header rather than consuming local: {run}");
    assert!(run.contains("<JavaStream<"),"actual shared stream state copy has no T Clone demand: {run}");
    assert!(!run.contains("compile_error!"),"{run}");
}

// Original Java distinction: collection_case must leave effects == 0 because
// .stream() dereferences values before create(); stream_case must make effects
// == 1 before max dereferences values. This is independent of reduction work.
const NULL_ORDER: &str=include_str!("../tests/fixtures/StreamSourceNullOrder.java");
#[test]
fn collection_creation_null_check_precedes_comparator_but_stored_stream_receiver_check_follows_it() {
    let output=crate::translate_source(NULL_ORDER);
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let collection=method(&output.rust,"StreamSourceNullOrder","collection_case");
    let stream=method(&output.rust,"StreamSourceNullOrder","stream_case");
    let position = |body: &str, marker: &str| body.find(marker)
        .unwrap_or_else(|| panic!("missing {marker:?} in actual source method: {body}"));
    assert!(position(collection,"__java_stream_creation_source")<position(collection,"StreamSourceNullOrder::create("),"{collection}");
    assert!(position(collection,"NullPointerException")<position(collection,"StreamSourceNullOrder::create("),"collection creation checks before callback factory: {collection}");
    assert!(!stream.contains("__java_stream_creation_source"),"stored stream does not create a new collection pipeline: {stream}");
    assert!(position(stream,"StreamSourceNullOrder::create(")<position(stream,"null stream"),"terminal checks receiver after evaluating callback factory: {stream}");
    assert_eq!(collection.matches("StreamSourceNullOrder::create(").count(),1);
    assert_eq!(stream.matches("StreamSourceNullOrder::create(").count(),1);
    assert!(!stream.contains("::clone(values.as_ref())"),
        "nullable stream header clone must borrow the complete Option rather than its element: {stream}");
    assert!(stream.contains("::clone(&values)"),
        "the actual nullable stream header is copied through a whole-carrier loan: {stream}");
    assert!(!collection.contains("compile_error!")&&!stream.contains("compile_error!"),"{collection}\n{stream}");
}

#[test]
fn source_native_names_do_not_acquire_header_copy_permission() {
    let output=crate::translate_source(r#"
class Comparator { int compare(int a,int b){return 0;} }
class Stream { int max(Comparator cmp){return 3;} }
class SourceStagingBoundary { static int run(Stream s,Comparator c){return s.max(c)+s.max(c);} }
"#);
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let run=method(&output.rust,"SourceStagingBoundary","run");
    assert!(!run.contains("__java_stream_source_before_comparator"),"SOURCE body is not a native stream: {run}");
    assert!(!run.contains("<JavaStream<"),"no builtin stream header from SOURCE leaf: {run}");
}

#[test]
fn selected_stream_item_survives_overlapping_external_summaries_at_source_arguments() {
    let source = include_str!("../tests/fixtures/native_stream_iterator/NativeStreamIteratorProbe.java");
    let text = publication_test_lower_owner(
        vec![("NativeStreamIteratorProbe.java", source)],
        "NativeStreamIteratorProbe", "run", "NativeStreamIteratorProbe",
    );
    let run = method(&text, "NativeStreamIteratorProbe", "run");
    assert!(run.contains("NativeStreamIteratorProbe::acquire_items("), "{run}");
    assert!(!run.contains("&Stream") && !run.contains("compile_error!"),
        "an actual Item stream must not be relabelled String before its SOURCE formal: {run}");
}
