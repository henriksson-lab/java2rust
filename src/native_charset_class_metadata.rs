//! Finite original-JDK class metadata for the compiled charset profiles.
//! This table grants no executable loading, initialization or constructors.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

const DATA: &str = include_str!("../runtime/java-charset/data/original-classes.tsv");
const REGISTRY: &str = include_str!("../runtime/java-charset/data/registry.tsv");

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OriginalClassRow {
    pub canonical_name: &'static str,
    pub actual_class: &'static str,
    pub module: &'static str,
    pub loader: &'static str,
    pub parents: &'static [&'static str],
}

struct Packet {
    charsets: Vec<OriginalClassRow>,
    throwables: Vec<OriginalClassRow>,
    coder_values: Vec<OriginalClassRow>,
    builtin_coders: Vec<OriginalClassRow>,
    date: OriginalClassRow,
}

// Finite observed builtin classes, not an execution or initialization grant.
const BUILTIN_CODER_CLASSES: &[(&str, &str)] = &[
    ("java.nio.charset.CharsetDecoder", "java.lang.Object"),
    ("java.nio.charset.CharsetEncoder", "java.lang.Object"),
    ("sun.nio.cs.ISO_8859_1$Decoder", "java.nio.charset.CharsetDecoder"),
    ("sun.nio.cs.ISO_8859_1$Encoder", "java.nio.charset.CharsetEncoder"),
    ("sun.nio.cs.US_ASCII$Decoder", "java.nio.charset.CharsetDecoder"),
    ("sun.nio.cs.US_ASCII$Encoder", "java.nio.charset.CharsetEncoder"),
    ("sun.nio.cs.UTF_16$Decoder", "sun.nio.cs.UnicodeDecoder"),
    ("sun.nio.cs.UTF_16$Encoder", "sun.nio.cs.UnicodeEncoder"),
    ("sun.nio.cs.UTF_16BE$Decoder", "sun.nio.cs.UnicodeDecoder"),
    ("sun.nio.cs.UTF_16BE$Encoder", "sun.nio.cs.UnicodeEncoder"),
    ("sun.nio.cs.UTF_16LE$Decoder", "sun.nio.cs.UnicodeDecoder"),
    ("sun.nio.cs.UTF_16LE$Encoder", "sun.nio.cs.UnicodeEncoder"),
    ("sun.nio.cs.UTF_8$Decoder", "java.nio.charset.CharsetDecoder"),
    ("sun.nio.cs.UTF_8$Encoder", "java.nio.charset.CharsetEncoder"),
    ("sun.nio.cs.UnicodeDecoder", "java.nio.charset.CharsetDecoder"),
    ("sun.nio.cs.UnicodeEncoder", "java.nio.charset.CharsetEncoder"),
];

struct ClassDeclaration {
    module: &'static str,
    loader: &'static str,
    superclass: &'static str,
    interfaces: Vec<&'static str>,
    interface: bool,
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.split('.').all(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '_' | '$'))
                && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$'))
        })
}

fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn origin(module: &str, loader: &str) -> bool {
    matches!(
        (module, loader),
        ("java.base", "bootstrap") | ("jdk.charsets", "platform")
    )
}

fn names(value: &'static str) -> Result<Vec<&'static str>, String> {
    if value.is_empty() {
        return Ok(Vec::new());
    }
    let result: Vec<_> = value.split(',').collect();
    if !result.iter().all(|name| identifier(name))
        || result.iter().copied().collect::<BTreeSet<_>>().len() != result.len()
    {
        return Err("invalid/duplicate native metadata parent".into());
    }
    Ok(result)
}

fn closure<'a>(
    name: &'a str,
    declarations: &BTreeMap<&'a str, ClassDeclaration>,
    active: &mut BTreeSet<&'a str>,
    found: &mut BTreeSet<&'a str>,
) -> Result<(), String> {
    if !active.insert(name) {
        return Err("native metadata ancestry cycle".into());
    }
    let declaration = declarations
        .get(name)
        .ok_or_else(|| format!("missing native class declaration: {name}"))?;
    for parent in (declaration.superclass != "<none>")
        .then_some(declaration.superclass)
        .into_iter()
        .chain(declaration.interfaces.iter().copied())
    {
        closure(parent, declarations, active, found)?;
        found.insert(parent);
    }
    active.remove(name);
    Ok(())
}

fn parse(data: &'static str, registry: &str, exceptions: &[&str]) -> Result<Packet, String> {
    let mut headers = BTreeMap::new();
    let mut charsets = BTreeMap::new();
    let mut throwables = BTreeMap::new();
    let mut dates = Vec::new();
    let mut declarations = BTreeMap::new();
    for line in data.lines() {
        if let Some(header) = line.strip_prefix('#') {
            let (name, value) = header
                .split_once('=')
                .ok_or("invalid native metadata header")?;
            if headers.insert(name, value).is_some() {
                return Err("duplicate native metadata header".into());
            }
            continue;
        }
        let fields: Vec<_> = line.split('\t').collect();
        match fields.as_slice() {
            [
                kind @ ("CHARSET" | "THROWABLE" | "DATE"),
                canonical,
                actual,
                module,
                loader,
                parents,
            ] => {
                if canonical.is_empty() || !identifier(actual) || !origin(module, loader) {
                    return Err("invalid native original class row".into());
                }
                let parents = names(parents)?;
                if parents.contains(actual) {
                    return Err("native class is its own parent".into());
                }
                let row = OriginalClassRow {
                    canonical_name: canonical,
                    actual_class: actual,
                    module,
                    loader,
                    parents: Box::leak(parents.into_boxed_slice()),
                };
                match *kind {
                    "CHARSET" => {
                        if charsets.insert(*canonical, row).is_some() {
                            return Err("duplicate canonical native charset".into());
                        }
                    }
                    "THROWABLE" => {
                        if canonical != actual
                            || *module != "java.base"
                            || *loader != "bootstrap"
                            || throwables.insert(*canonical, row).is_some()
                        {
                            return Err("invalid/duplicate native Throwable class".into());
                        }
                    }
                    _ => dates.push(row),
                }
            }
            [
                "CLASS",
                name,
                module,
                loader,
                loader_class,
                superclass,
                interfaces,
                interface,
                hash,
                size,
            ] => {
                if !identifier(name)
                    || !origin(module, loader)
                    || !digest(hash)
                    || size.parse::<usize>().ok().is_none_or(|size| size == 0)
                    || (*superclass != "<none>" && !identifier(superclass))
                    || !matches!(*interface, "true" | "false")
                    || !matches!(
                        (*loader, *loader_class),
                        ("bootstrap", "<none>")
                            | (
                                "platform",
                                "jdk.internal.loader.ClassLoaders$PlatformClassLoader"
                            )
                    )
                {
                    return Err("invalid native class declaration/provenance".into());
                }
                let declaration = ClassDeclaration {
                    module,
                    loader,
                    superclass,
                    interfaces: names(interfaces)?,
                    interface: *interface == "true",
                };
                if declaration.interface && *superclass != "<none>" {
                    return Err("native interface claims a superclass".into());
                }
                if declarations.insert(*name, declaration).is_some() {
                    return Err("duplicate native class declaration".into());
                }
            }
            _ => return Err("invalid native class metadata row schema".into()),
        }
    }
    let expected_headers = [
        "schema",
        "jdk_version",
        "preparation_result_sha256",
        "oracle_source_sha256",
        "oracle_class_sha256",
        "registry_sha256",
        "native_catalogue_source_sha256",
        "jdk_modules_sha256",
    ];
    if headers.len() != expected_headers.len()
        || expected_headers
            .iter()
            .any(|key| !headers.contains_key(key))
        || headers["schema"] != "java-native-original-classes-v1"
        || headers["jdk_version"] != "19.0.2"
        || headers
            .iter()
            .any(|(key, value)| key.ends_with("_sha256") && !digest(value))
    {
        return Err("invalid/missing native class metadata provenance".into());
    }
    let mut expected = BTreeSet::new();
    for line in registry.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<_> = line.split('\t').collect();
        if fields.len() != 5 || fields[0].is_empty() || !expected.insert(fields[0]) {
            return Err("invalid/duplicate charset registry profile".into());
        }
    }
    if expected != charsets.keys().copied().collect() {
        return Err("native class metadata/charset registry census differs".into());
    }
    let expected: BTreeSet<_> = exceptions
        .iter()
        .copied()
        .filter(|name| *name != "java.lang.Object")
        .collect();
    if expected != throwables.keys().copied().collect() {
        return Err("native class metadata/Throwable catalogue census differs".into());
    }
    let [date] = dates.as_slice() else {
        return Err("native Date metadata census differs".into());
    };
    if date.canonical_name != "java.util.Date"
        || date.actual_class != "java.util.Date"
        || date.module != "java.base"
        || date.loader != "bootstrap"
    {
        return Err("native Date metadata identity differs".into());
    }
    let mut used = BTreeSet::new();
    for row in charsets
        .values()
        .chain(throwables.values())
        .chain(dates.iter())
    {
        let declaration = declarations
            .get(row.actual_class)
            .ok_or("missing original class declaration")?;
        if declaration.interface
            || declaration.module != row.module
            || declaration.loader != row.loader
        {
            return Err("original class declaration/origin differs".into());
        }
        let mut found = BTreeSet::new();
        closure(
            row.actual_class,
            &declarations,
            &mut BTreeSet::new(),
            &mut found,
        )?;
        if found != row.parents.iter().copied().collect() {
            return Err("native original class transitive ancestry differs".into());
        }
        used.insert(row.actual_class);
        used.extend(found);
    }
    // These are finite original CLASS observations, not Throwable/profile
    // roots. They supply origin/ancestry only; provider selection separately
    // proves that a native executable reference carrier exists.
    let mut coder_values = Vec::new();
    for name in ["java.nio.charset.CoderResult", "java.nio.charset.CodingErrorAction"] {
        let declaration = declarations.get(name).ok_or("missing original coder value class")?;
        if declaration.module != "java.base" || declaration.loader != "bootstrap"
            || declaration.interface || declaration.superclass != "java.lang.Object"
            || !declaration.interfaces.is_empty()
        { return Err("coder value original class edge/origin differs".into()); }
        let mut found = BTreeSet::new();
        closure(name, &declarations, &mut BTreeSet::new(), &mut found)?;
        used.insert(name);
        used.extend(found.iter().copied());
        coder_values.push(OriginalClassRow {
            canonical_name: name, actual_class: name,
            module: declaration.module, loader: declaration.loader,
            parents: Box::leak(found.into_iter().collect::<Vec<_>>().into_boxed_slice()),
        });
    }
    let mut builtin_coders = Vec::new();
    for &(name, parent) in BUILTIN_CODER_CLASSES {
        let declaration = declarations.get(name).ok_or("missing original builtin coder class")?;
        if declaration.module != "java.base" || declaration.loader != "bootstrap"
            || declaration.interface || declaration.superclass != parent
            || !declaration.interfaces.is_empty()
        { return Err("builtin coder original class edge/origin differs".into()); }
        let mut found = BTreeSet::new();
        closure(name, &declarations, &mut BTreeSet::new(), &mut found)?;
        used.insert(name);
        used.extend(found.iter().copied());
        builtin_coders.push(OriginalClassRow {
            canonical_name: name, actual_class: name,
            module: declaration.module, loader: declaration.loader,
            parents: Box::leak(found.into_iter().collect::<Vec<_>>().into_boxed_slice()),
        });
    }
    if used != declarations.keys().copied().collect() {
        return Err("native class declaration census exceeds original closure".into());
    }
    Ok(Packet {
        charsets: charsets.into_values().collect(),
        throwables: throwables.into_values().collect(),
        coder_values,
        builtin_coders,
        date: date.clone(),
    })
}

fn packet() -> &'static Packet {
    static PACKET: OnceLock<Packet> = OnceLock::new();
    PACKET.get_or_init(|| {
        let exceptions: Vec<_> = crate::stdlib::JDK_EXCEPTION_BINARY_NAMES
            .iter()
            .map(|(_, binary)| *binary)
            .collect();
        parse(DATA, REGISTRY, &exceptions)
            .expect("authenticated finite native class metadata packet")
    })
}

pub(crate) fn charset_rows() -> &'static [OriginalClassRow] {
    &packet().charsets
}
pub(crate) fn throwable_rows() -> &'static [OriginalClassRow] {
    &packet().throwables
}
pub(crate) fn coder_value_rows() -> &'static [OriginalClassRow] {
    &packet().coder_values
}
pub(crate) fn builtin_coder_rows() -> &'static [OriginalClassRow] {
    &packet().builtin_coders
}
pub(crate) fn date_row() -> &'static OriginalClassRow {
    &packet().date
}
pub(crate) fn charset_runtime_classes() -> &'static [&'static str] {
    static CLASSES: OnceLock<Vec<&'static str>> = OnceLock::new();
    CLASSES.get_or_init(|| {
        charset_rows()
            .iter()
            .map(|row| row.actual_class)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    })
}

/// Native metadata lookup only: a row cannot construct/load/initialize a class.
pub(crate) fn runtime_support() -> String {
    let mut text = String::from(
        "\npub fn java_native_charset_original_class_metadata(canonical: &str) -> (&'static str, &'static [&'static str]) {\n    match canonical {\n",
    );
    for row in charset_rows() {
        text.push_str(&format!(
            "        {:?} => ({:?}, &{:?}),\n",
            row.canonical_name, row.actual_class, row.parents
        ));
    }
    text.push_str("        _ => panic!(\"native Charset original class metadata unavailable for {canonical:?}\"),\n    }\n}\n");
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exceptions() -> Vec<&'static str> {
        crate::stdlib::JDK_EXCEPTION_BINARY_NAMES
            .iter()
            .map(|(_, binary)| *binary)
            .collect()
    }

    #[test]
    fn exact_original_packet_retains_profiles_origins_ancestry_and_provenance() {
        let parsed = parse(DATA, REGISTRY, &exceptions()).unwrap();
        assert_eq!(parsed.charsets.len(), 173);
        assert_eq!(parsed.throwables.len(), 83);
        assert_eq!(parsed.builtin_coders.len(), 16);
        assert_eq!(parsed.coder_values.len(), 2);
        for value in &parsed.coder_values {
            assert_eq!((value.module, value.loader), ("java.base", "bootstrap"));
            assert_eq!(value.parents, &["java.lang.Object"]);
        }
        for name in ["java.nio.charset.CharacterCodingException", "java.nio.charset.MalformedInputException", "java.nio.charset.UnmappableCharacterException"] {
            let row = parsed.throwables.iter().find(|row| row.canonical_name == name).unwrap();
            assert!(row.parents.contains(&"java.io.IOException"));
            assert!(row.parents.contains(&"java.lang.Exception"));
            assert!(!row.parents.contains(&"java.lang.RuntimeException"));
        }
        assert_eq!(
            parsed
                .charsets
                .iter()
                .filter(|row| row.module == "java.base" && row.loader == "bootstrap")
                .count(),
            63
        );
        assert_eq!(
            parsed
                .charsets
                .iter()
                .filter(|row| row.module == "jdk.charsets" && row.loader == "platform")
                .count(),
            110
        );
        let utf8 = parsed
            .charsets
            .iter()
            .find(|row| row.canonical_name == "UTF-8")
            .unwrap();
        assert_eq!(utf8.actual_class, "sun.nio.cs.UTF_8");
        assert!(utf8.parents.contains(&"sun.nio.cs.Unicode"));
        assert!(
            utf8.parents
                .contains(&"sun.nio.cs.HistoricallyNamedCharset")
        );
        assert_eq!(charset_runtime_classes().len(), 173);
        assert_eq!(date_row().actual_class, "java.util.Date");
        assert_eq!(throwable_rows().len(), 83);
        let invalid_mark = parsed
            .throwables
            .iter()
            .find(|row| row.canonical_name == "java.nio.InvalidMarkException")
            .unwrap();
        assert_eq!(invalid_mark.actual_class, "java.nio.InvalidMarkException");
        assert_eq!(
            (invalid_mark.module, invalid_mark.loader),
            ("java.base", "bootstrap")
        );
        assert_eq!(
            invalid_mark
                .parents
                .iter()
                .copied()
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([
                "java.io.Serializable",
                "java.lang.Exception",
                "java.lang.Object",
                "java.lang.RuntimeException",
                "java.lang.Throwable",
                "java.lang.IllegalStateException"
            ])
        );
        let invalid_mark_class = DATA
            .lines()
            .find(|line| line.starts_with("CLASS\tjava.nio.InvalidMarkException\t"))
            .unwrap()
            .split('\t')
            .collect::<Vec<_>>();
        assert_eq!(
            &invalid_mark_class[2..8],
            &[
                "java.base",
                "bootstrap",
                "<none>",
                "java.lang.IllegalStateException",
                "",
                "false"
            ]
        );
        assert!(digest(invalid_mark_class[8]));
        assert!(invalid_mark_class[9].parse::<usize>().unwrap() > 0);
        let support = runtime_support();
        assert!(support.contains("\"UTF-8\" => (\"sun.nio.cs.UTF_8\""));
        assert!(!support.contains("Class.forName") && !support.contains("ClassNotFoundException"));
    }

    #[test]
    fn builtin_coder_metadata_requires_exact_edges_origins_and_complete_closure() {
        let parsed = parse(DATA, REGISTRY, &exceptions()).unwrap();
        for (name, parent) in BUILTIN_CODER_CLASSES {
            let row = parsed.builtin_coders.iter().find(|row| row.actual_class == *name).unwrap();
            assert_eq!((row.module, row.loader), ("java.base", "bootstrap"));
            assert!(row.parents.contains(parent), "{name}");
            assert!(row.parents.contains(&"java.lang.Object"), "{name}");
            let declaration = DATA.lines().find(|line| line.starts_with(&format!("CLASS\t{name}\t"))).unwrap();
            for altered in [
                DATA.replace(&format!("{declaration}\n"), ""),
                DATA.replace(declaration, &declaration.replace("java.base\tbootstrap", "jdk.charsets\tplatform")),
                DATA.replace(declaration, &declaration.replacen(&format!("\t{parent}\t"), "\tjava.lang.String\t", 1)),
            ] {
                assert!(parse(Box::leak(altered.into_boxed_str()), REGISTRY, &exceptions()).is_err(), "{name}");
            }
        }
        let malfunction = parsed.throwables.iter().find(|row| row.actual_class == "java.nio.charset.CoderMalfunctionError").unwrap();
        assert!(malfunction.parents.contains(&"java.lang.Error"));
        assert!(!malfunction.parents.contains(&"java.lang.Exception"));
    }

    #[test]
    fn packet_rejects_duplicate_missing_malformed_and_unproven_profiles() {
        let charset = DATA
            .lines()
            .find(|line| line.starts_with("CHARSET\tUTF-8\t"))
            .unwrap();
        let class = DATA
            .lines()
            .find(|line| line.starts_with("CLASS\tsun.nio.cs.UTF_8\t"))
            .unwrap();
        let invalid_mark = DATA
            .lines()
            .find(|line| line.starts_with("THROWABLE\tjava.nio.InvalidMarkException\t"))
            .unwrap();
        let invalid_mark_class = DATA
            .lines()
            .find(|line| line.starts_with("CLASS\tjava.nio.InvalidMarkException\t"))
            .unwrap();
        for altered in [
            format!("{DATA}{invalid_mark}\n"),
            DATA.replace(&format!("{invalid_mark}\n"), ""),
            DATA.replace(
                invalid_mark,
                &invalid_mark.replace(",java.lang.IllegalStateException", ""),
            ),
            DATA.replace(
                invalid_mark_class,
                &invalid_mark_class.replace(
                    "java.lang.IllegalStateException",
                    "java.lang.RuntimeException",
                ),
            ),
            DATA.replace(
                invalid_mark_class,
                &invalid_mark_class.replace("java.base\tbootstrap", "jdk.charsets\tplatform"),
            ),
            format!("{DATA}{charset}\n"),
            DATA.replace(&format!("{charset}\n"), ""),
            DATA.replace(
                charset,
                &charset.replace("sun.nio.cs.UTF_8", "java.nio.charset.Charset"),
            ),
            DATA.replace(
                charset,
                &charset.replace("java.base\tbootstrap", "jdk.charsets\tbootstrap"),
            ),
            DATA.replace(charset, &charset.replace(",sun.nio.cs.Unicode", "")),
            DATA.replace(&format!("{class}\n"), ""),
            format!("#jdk_version=19.0.2\n{DATA}"),
            DATA.replace("#schema=java-native-original-classes-v1", "#schema=unknown"),
        ] {
            let altered: &'static str = Box::leak(altered.into_boxed_str());
            assert!(parse(altered, REGISTRY, &exceptions()).is_err());
        }
        assert!(parse(DATA, "UTF-8\ttrue\tUTF8\t3f\tfffd\n", &exceptions()).is_err());
        assert!(parse(DATA, REGISTRY, &[]).is_err());
    }
}
