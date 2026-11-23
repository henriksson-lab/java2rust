use super::*;

#[test]
fn to_chars_uses_code_units_and_preserves_checked_argument_completion() {
    let source = r#"
class CharacterCharsProbe {
    static int calls;
    static int point(boolean fail) throws Exception {
        calls++;
        if (fail) throw new Exception("point source");
        return 0x1f600;
    }
    static char first() throws Exception { return Character.toChars(point(false))[0]; }
    static int rejected() {
        try { Character.toChars(0x110000); return 1; }
        catch (IllegalArgumentException expected) { return 0; }
    }
}
"#;
    let translated = crate::translate_source(source);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let owner = translated.rust.split_once("impl CharacterCharsProbe {").expect("actual source owner").1;
    let first = owner.split_once("pub fn first").expect("actual source method").1
        .split("\n    pub fn ").next().unwrap();
    assert_eq!(first.matches("CharacterCharsProbe::point(").count(), 1, "{first}");
    assert!(first.contains("java_character_to_chars_result"), "{first}");
    assert!(first.contains("java_character_to_chars_result(CharacterCharsProbe::point(false)")
        && (first.contains("point(false)?") || first.contains("point(false).unwrap_or_else(")),
        "the actual argument completes once before toChars: {first}");
    assert!(first.contains("java_character_to_chars_result") && first.contains("?"),
        "the checked array producer must complete before indexing: {first}");
    assert!(!translated.rust.contains("pub fn java_character_to_chars(code_point: i32) -> Vec<char>"));
    let floating = match java_floating_point_display_support_item() {
        crate::rust_ir::RustItem::Raw(text) => text,
        _ => unreachable!(),
    };
    assert!(!floating.contains("JavaException"), "standalone floating display must not acquire Character dependencies");
    assert!(!floating.contains("JavaCodeUnit"));
}

#[test]
fn to_chars_runtime_retains_bmp_surrogates_supplementary_pairs_and_java_errors() {
    let translated = crate::translate_source("class CharacterCharsAnchor { static char first(int point) { return Character.toChars(point)[0]; } }");
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let body = r#"
mod character_chars_runtime_probe {
    use super::*;
    fn units(point:i32)->Vec<u16> {
        java_character_to_chars_result(point).unwrap().into_iter().map(JavaCodeUnit::as_u16).collect()
    }
    pub fn run() {
        for point in 0..=0xffff {
            assert_eq!(units(point),vec![point as u16]);
        }
        assert_eq!(units(0x10000),vec![0xd800,0xdc00]);
        assert_eq!(units(0x1f600),vec![0xd83d,0xde00]);
        assert_eq!(units(0x10ffff),vec![0xdbff,0xdfff]);
        for point in [-1,i32::MIN,0x110000,i32::MAX] {
            assert_eq!(java_character_to_chars_result(point).unwrap_err().class_name(),"IllegalArgumentException");
        }
    }
}
fn main(){character_chars_runtime_probe::run();}
"#;
    let source = format!("{}\n{body}", translated.rust);
    let root = std::env::temp_dir().join(format!("character_to_chars_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let path=root.join("probe.rs");let binary=root.join("probe");std::fs::write(&path,source).unwrap();
    let mut libraries=Vec::new();
    for bundle in translated.runtime_bundles() {
        let export=root.join(format!("runtime-bundle-{}",bundle.name()));bundle.write_to(&export).unwrap();
        let name=bundle.cargo_package_name().replace('-',"_");let library=root.join(format!("lib{name}.rlib"));
        let compiled=std::process::Command::new("rustc").args(["--edition=2024","--crate-type=rlib","--crate-name"]).arg(&name)
            .args(["-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
            .arg(bundle.cargo_path_at(&export).join("src/lib.rs")).arg("-o").arg(&library).output().unwrap();
        assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),root.display());libraries.push((name,library));
    }
    let mut command=std::process::Command::new("rustc");
    command.args(["--edition=2024","--crate-name","character_chars_runtime_probe","-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
        .arg(&path).arg("-o").arg(&binary);
    for(name,library)in libraries {command.arg("--extern").arg(format!("{name}={}",library.display()));}
    let compiled=command.output().unwrap();assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),root.display());
    let run=std::process::Command::new(&binary).env("RUST_MIN_STACK","8388608").output().unwrap();
    assert!(run.status.success(),"{}; retained {}",String::from_utf8_lossy(&run.stderr),root.display());
    std::fs::remove_dir_all(root).unwrap();
}
