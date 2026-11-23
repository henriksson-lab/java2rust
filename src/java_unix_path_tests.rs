use crate::java_unix_path::{JavaUnixFileSystem, JavaUnixPath, JavaUnixPathError};
use std::sync::Arc;

fn fs() -> JavaUnixFileSystem { JavaUnixFileSystem::new_default(b"/work").unwrap() }
fn units(text: &str) -> Vec<u16> { text.encode_utf16().collect() }
fn path(fs: &JavaUnixFileSystem, text: &str) -> JavaUnixPath {
    JavaUnixPath::from_utf16(fs, &units(text), &[]).unwrap()
}

#[test]
fn factory_preserves_values_without_interning_distinct_original_owners() {
    let fs = fs();
    for (input, expected) in [("///a//b///", "/a/b"), ("//", "/"), ("", ""),
        ("a/./b/../c", "a/./b/../c"), ("a\\b", "a\\b"), ("a%20b", "a%20b")] {
        let first = path(&fs, input); let second = path(&fs, input);
        assert_eq!(first.native_text(), expected);
        assert_eq!(first, second);
        assert!(!first.same_reference(&second));
        assert!(first.same_reference(&first.clone()));
        assert!(first.file_system().same_reference(&fs));
    }
    let first = path(&fs, "é/😀");
    assert_eq!(first.bytes(), "é/😀".as_bytes());
    let cache = first.text_units();
    assert_eq!(cache.as_ref(), units("é/😀").as_slice());
    assert!(Arc::ptr_eq(&cache, &first.text_units()));
    assert!(Arc::ptr_eq(&cache, &first.clone().text_units()));
}

#[test]
fn string_varargs_join_is_distinct_from_path_resolve() {
    let fs = fs();
    for (first, more, expected) in [
        ("a", vec!["", "b/"], "a/b"),
        ("a", vec!["/b"], "a/b"),
        ("", vec!["/a", "b"], "/a/b"),
    ] {
        let more = more.into_iter().map(units).collect::<Vec<_>>();
        let joined = JavaUnixPath::from_utf16(&fs, &units(first), &more).unwrap();
        assert_eq!(joined.native_text(), expected);
    }
    let base = path(&fs, "a"); let absolute = path(&fs, "/b");
    let resolved = base.resolve(&absolute).unwrap();
    assert!(resolved.same_reference(&absolute));
    assert_eq!(resolved.native_text(), "/b");
}

#[test]
fn nulls_are_checked_before_invalid_path_encoding_with_original_argument_order() {
    let fs = fs(); let nul = [97, 0, 98]; let bad = [97, 0xd800, 98];
    let null_segment = [None]; let empty = [];
    assert_eq!(JavaUnixPath::from_nullable_utf16(&fs, None, None).unwrap_err(), JavaUnixPathError::NullFirst);
    assert_eq!(JavaUnixPath::from_nullable_utf16(&fs, None, Some(&null_segment)).unwrap_err(), JavaUnixPathError::NullFirst);
    for first in [&nul[..], &bad[..]] {
        assert_eq!(JavaUnixPath::from_nullable_utf16(&fs, Some(first), None).unwrap_err(), JavaUnixPathError::NullMoreArray);
        assert_eq!(JavaUnixPath::from_nullable_utf16(&fs, Some(first), Some(&null_segment)).unwrap_err(), JavaUnixPathError::NullSegment { index: 0 });
        assert!(matches!(JavaUnixPath::from_nullable_utf16(&fs, Some(first), Some(&empty)), Err(JavaUnixPathError::InvalidPath(_))));
    }
}

#[test]
fn invalid_path_payload_distinguishes_raw_nul_input_and_normalized_utf16_encoding() {
    let fs = fs();
    for (bad_unit, reason, normalized_input) in [
        (0, "Nul character not allowed", false),
        (0xd800, "Malformed input or input contains unmappable characters", true),
        (0xdc00, "Malformed input or input contains unmappable characters", true),
    ] {
        let original = vec![97, 47, 47, bad_unit, 47, 98, 47];
        let error = JavaUnixPath::from_utf16(&fs, &original, &[]).unwrap_err();
        let JavaUnixPathError::InvalidPath(error) = error else { panic!("typed InvalidPath data"); };
        assert_eq!(error.reason, reason); assert_eq!(error.index, -1);
        assert_eq!(error.input, if normalized_input { vec![97, 47, bad_unit, 47, 98] } else { original });
    }
}

#[test]
fn unsigned_utf8_hash_and_comparison_match_native_jdk_path_values() {
    let fs = fs(); let latin = path(&fs, "é"); let emoji = path(&fs, "😀");
    assert_eq!(latin.java_hash_code(), 6214);
    assert_eq!(emoji.java_hash_code(), 7307479);
    assert_eq!(latin.compare_to(&emoji).unwrap(), -45);
    assert_ne!(path(&fs, "a/./b"), path(&fs, "a/b"));
    let other_fs = JavaUnixFileSystem::new_default(b"/work").unwrap();
    let foreign_context = path(&other_fs, "é");
    assert_ne!(latin, foreign_context, "separate selected filesystem contexts cannot be silently mixed");
    assert_eq!(latin.compare_to(&foreign_context).unwrap_err(), JavaUnixPathError::DifferentFileSystem);
    assert_eq!(latin.resolve(&foreign_context).unwrap_err(), JavaUnixPathError::DifferentFileSystem);
}

#[test]
fn path_components_preserve_measured_reference_reuse_and_new_births() {
    let fs = fs(); let one = path(&fs, "a"); let many = path(&fs, "a/b");
    assert!(one.file_name().unwrap().same_reference(&one));
    assert!(one.parent().is_none());
    assert!(!one.name(0).unwrap().same_reference(&one));
    let filename = many.file_name().unwrap();
    assert_eq!(filename.native_text(), "b");
    assert!(!filename.same_reference(&many.file_name().unwrap()));
    let parent = many.parent().unwrap(); assert_eq!(parent.native_text(), "a");
    assert!(!parent.same_reference(&many.parent().unwrap()));
    let empty = path(&fs, ""); assert_eq!(empty.name_count(), 1);
    assert!(!empty.file_name().unwrap().same_reference(&empty));
    let subpath = one.subpath(0, 1).unwrap(); assert_eq!(subpath, one);
    assert!(!subpath.same_reference(&one));
    let iter = one.iter().collect::<Vec<_>>(); assert_eq!(iter.len(), 1);
    assert_eq!(iter[0], one); assert!(!iter[0].same_reference(&one));
    assert!(path(&fs, "/").iter().next().is_none());
    assert_eq!(empty.iter().map(|p|p.native_text().to_owned()).collect::<Vec<_>>(), vec![String::new()]);
    assert!(one.subpath(1, 1).is_err()); assert!(one.subpath(0, 2).is_err()); assert!(one.name(1).is_err());
}

#[test]
fn filesystem_root_and_absolute_paths_keep_distinct_original_ownership_rules() {
    let fs = fs(); let first = path(&fs, "/a"); let second = path(&fs, "/b");
    let root = first.root().unwrap();
    assert!(root.same_reference(&second.root().unwrap()));
    assert!(root.same_reference(&root.root().unwrap()));
    assert!(!root.same_reference(&path(&fs, "/")));
    assert!(Arc::ptr_eq(&root.text_units(), &fs.root().text_units()));
    let absolute = path(&fs, "/a/./b");
    assert!(absolute.to_absolute_path().same_reference(&absolute));
    let relative = path(&fs, "a/./b"); let converted = relative.to_absolute_path();
    assert_eq!(converted.native_text(), "/work/a/./b");
    assert!(!converted.same_reference(&relative.to_absolute_path()));
    assert_eq!(path(&fs, "").to_absolute_path().native_text(), "/work");
    // Root identity storage is acyclic: Debug remains finite after root/text publication.
    assert!(format!("{fs:?} {root:?}").len() < 4096);
}

#[test]
fn normalize_and_resolve_preserve_only_the_measured_source_or_argument_owners() {
    let fs = fs(); let simple = path(&fs, "a/b");
    assert!(simple.normalize().same_reference(&simple));
    let dotted = path(&fs, "a/./b/../c"); let normalized = dotted.normalize();
    assert_eq!(normalized.native_text(), "a/c"); assert!(!normalized.same_reference(&dotted));
    for (input, expected) in [("/..", "/"), ("a/../../b", "../b"), ("../a/..", ".."),
        ("./", ""), ("a/..", ""), ("/a/../..", "/"), ("../../..", "../../..")] {
        assert_eq!(path(&fs, input).normalize().native_text(), expected);
    }
    for input in ["/..", "/a/..", "/a/../.."] {
        let original = path(&fs, input); let result = original.normalize();
        assert!(result.same_reference(&fs.root()));
        assert!(result.same_reference(&original.normalize()));
    }
    let to_empty = path(&fs, "a/..");
    assert!(!to_empty.normalize().same_reference(&to_empty.normalize()));
    assert!(path(&fs, "/a").parent().unwrap().same_reference(&fs.root()));
    let empty = path(&fs, "");
    assert!(empty.normalize().same_reference(&empty));
    for base in [path(&fs, ""), path(&fs, "a"), path(&fs, "a/b"), path(&fs, "/a/b")] {
        let result = base.resolve(&empty).unwrap(); assert_eq!(result, base);
        assert!(!result.same_reference(&base) && !result.same_reference(&empty));
    }
    let next = path(&fs, "next"); let sibling = simple.resolve_sibling(&next).unwrap();
    assert_eq!(sibling.native_text(), "a/next");
    assert!(path(&fs, "a").resolve_sibling(&next).unwrap().same_reference(&next));
}
