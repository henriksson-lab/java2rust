//! Public pre-GENERATE javac selections. These are metadata observations, never
//! a language-adapter, original-body or caller-sensitive execution grant.
use super::*;
mod factories;
pub(crate) use factories::VerifiedReferenceFactory;
pub(super) use factories::bind_factories;

#[derive(Clone, Debug, PartialEq, Eq)]
struct ReferenceParent {
    name: String,
    descriptor: String,
    modifiers: Vec<String>,
    nested_functional: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct VerifiedMethodReferenceSelection {
    source: PathBuf,
    site: OriginalFunctionalSiteId,
    qualifier: Span,
    qualifier_kind: String,
    qualifier_tree: String,
    qualifier_type: OriginalJavaTypeSelection,
    qualifier_descriptor: String,
    mode: String,
    owner: ResultUseTarget,
    kind: String,
    name: String,
    descriptor: String,
    modifiers: Vec<String>,
    varargs: bool,
    declaration: Option<OriginalDeclarationId>,
    lexical_owner: ResultUseTarget,
    parent: Option<ReferenceParent>,
    factory: Option<VerifiedReferenceFactory>,
    factory_frontier: String,
    target_type: Option<OriginalJavaTypeSelection>,
}
impl VerifiedMethodReferenceSelection {
    pub(crate) fn target_type(&self) -> Option<&OriginalJavaTypeSelection> { self.target_type.as_ref() }
    pub(crate) fn validate_compiled_factory(&self,header:&classfile::ClassHeader,name:&str,descriptor:&str)->Result<(),String> {
        factories::validate_compiled_factory(self,header,name,descriptor)
    }
    pub(crate) fn factory(&self) -> Option<&VerifiedReferenceFactory> {
        self.factory.as_ref()
    }
    pub(crate) fn factory_frontier(&self) -> &str {
        &self.factory_frontier
    }
    pub(crate) fn source(&self) -> &Path {
        &self.source
    }
    pub(crate) fn original_site(&self) -> &OriginalFunctionalSiteId {
        &self.site
    }
    pub(crate) fn qualifier_span(&self) -> Span {
        self.qualifier
    }
    pub(crate) fn qualifier_element_kind(&self) -> &str {
        &self.qualifier_kind
    }
    pub(crate) fn qualifier_tree_kind(&self) -> &str {
        &self.qualifier_tree
    }
    pub(crate) fn qualifier_type(&self) -> &OriginalJavaTypeSelection {
        &self.qualifier_type
    }
    pub(crate) fn qualifier_descriptor(&self) -> &str {
        &self.qualifier_descriptor
    }
    pub(crate) fn mode(&self) -> &str {
        &self.mode
    }
    pub(crate) fn owner(&self) -> &ResultUseTarget {
        &self.owner
    }
    pub(crate) fn kind(&self) -> &str {
        &self.kind
    }
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn modifiers(&self) -> &[String] {
        &self.modifiers
    }
    pub(crate) fn is_varargs(&self) -> bool {
        self.varargs
    }
    pub(crate) fn source_declaration(&self) -> Option<&OriginalDeclarationId> {
        self.declaration.as_ref()
    }
    pub(crate) fn lexical_owner(&self) -> &ResultUseTarget {
        &self.lexical_owner
    }
}

fn selected(
    f: &[String],
    row: &OwnedFunctionalSelection,
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<Option<VerifiedMethodReferenceSelection>, String> {
    let text = &sources[&row.source];
    let qualifier = span(text, f, 4)?;
    let site = row.site.source_span();
    if qualifier.start() < site.start() || qualifier.end() >= site.end() {
        return Err("reference qualifier outside exact original expression".into());
    }
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .map_err(|e| e.to_string())?;
    let tree = parser
        .parse(text, None)
        .ok_or("reference syntax unavailable")?;
    let node = tree
        .root_node()
        .descendant_for_byte_range(site.start(), site.end())
        .filter(|n| n.kind() == "method_reference" && n.byte_range() == (site.start()..site.end()))
        .ok_or("reference is not exact raw syntax")?;
    let mut cursor = node.walk();
    let first = node
        .named_children(&mut cursor)
        .next()
        .ok_or("reference qualifier missing")?;
    if first.byte_range() != (qualifier.start()..qualifier.end()) {
        return Err("reference qualifier differs from actual syntax child".into());
    }
    let mut cursor = node.walk();
    let syntax_constructor = node
        .children(&mut cursor)
        .last()
        .is_some_and(|n| n.kind() == "new");
    if !matches!(f[7].as_str(), "NEW" | "INVOKE") || (f[7] == "NEW") != syntax_constructor {
        return Err("reference constructor/invocation mode differs".into());
    }
    if f[24] == "UNSUPPORTED" {
        if f[25].is_empty() || f[10..23].iter().any(|s| !s.is_empty()) {
            return Err("unsupported reference claims selected-member facts".into());
        }
        return Ok(None);
    }
    if f[24] != "SELECTED" || !f[25].is_empty() {
        return Err("invalid reference status".into());
    }
    let qualifier_type = graph(&f[10])?;
    classfile::field_descriptor(&f[11])?;
    if let Some(descriptor) = executable_types::graph_descriptor(&qualifier_type) {
        if descriptor != f[11] {
            return Err("reference qualifier graph/ABI disagree".into());
        }
    }
    let owner = result_use::parse_target(&f[12], sources, parsed)?;
    let lexical_owner = result_use::parse_target(&f[22], sources, parsed)?;
    if owner.array_depth() != 0
        || lexical_owner.array_depth() != 0
        || lexical_owner.origin() != "SOURCE"
    {
        return Err("reference target/lexical owner is not a declared Source caller".into());
    }
    let mut at = node.parent();
    while let Some(parent) = at {
        if matches!(
            parent.kind(),
            "class_declaration"
                | "interface_declaration"
                | "enum_declaration"
                | "record_declaration"
                | "annotation_type_declaration"
        ) {
            if let Some(id) = lexical_owner.source_declaration() {
                let unit = parsed
                    .get(&row.source)
                    .ok_or("reference original parser unit missing")?;
                if unit
                    .original_syntax
                    .named_type_declaration_at(Span::new(parent.start_byte(), parent.end_byte()))
                    != Some(id)
                {
                    return Err(
                        "reference lexical owner differs from nearest original declaration".into(),
                    );
                }
            }
            break;
        }
        at = parent.parent();
    }
    let constructor = f[7] == "NEW";
    let parent = if f.len() == 30 && !f[26].is_empty() {
        let mut at = node.parent();
        let mut nested = false;
        let mut found = None;
        while let Some(n) = at {
            if n.kind() == "lambda_expression" {
                nested = true;
            }
            if matches!(n.kind(), "method_declaration" | "constructor_declaration") {
                found = Some(n);
                break;
            }
            if matches!(
                n.kind(),
                "class_declaration" | "interface_declaration" | "class_body"
            ) {
                break;
            }
            at = n.parent();
        }
        let OriginalExecutableContext::NamedCallable(id) = row
            .context
            .as_ref()
            .ok_or("reference parent lacks context")?
        else {
            return Err("reference parent is not genuine named callable".into());
        };
        if found.is_none_or(|n| n.byte_range() != (id.start..id.end))
            || f[26]
                != if row.context.as_ref().unwrap().kind() == "CONSTRUCTOR" {
                    "<init>"
                } else {
                    id.original_name()
                }
            || f[29]
                != if nested {
                    "NESTED_FUNCTIONAL"
                } else {
                    "DIRECT_NAMED"
                }
        {
            return Err("reference parent differs from exact original callable/scope".into());
        }
        classfile::method_descriptor(&f[27])?;
        Some(ReferenceParent {
            name: f[26].clone(),
            descriptor: f[27].clone(),
            modifiers: flags(&f[28])?,
            nested_functional: nested,
        })
    } else {
        if f.len() == 30
            && (f[26..30].iter().any(|s| !s.is_empty())
                || matches!(
                    row.context,
                    Some(OriginalExecutableContext::NamedCallable(_))
                ))
        {
            return Err("reference lost named callable identity".into());
        }
        None
    };
    if !constructor {
        let mut cursor = node.walk();
        if node
            .named_children(&mut cursor)
            .last()
            .and_then(|n| text.get(n.byte_range()))
            != Some(f[14].as_str())
        {
            return Err("reference selected name differs from original syntax".into());
        }
    }
    let descriptor = classfile::method_descriptor(&f[15])?;
    if (constructor
        && (f[13] != "CONSTRUCTOR"
            || f[14] != "<init>"
            || descriptor.result() != &classfile::ValueType::Void))
        || (!constructor && (f[13] != "METHOD" || f[14].is_empty() || f[14].starts_with('<')))
    {
        return Err("reference selected executable kind/name/ABI disagree".into());
    }
    let modifiers = flags(&f[16])?;
    if constructor && modifiers.iter().any(|s| s == "STATIC") {
        return Err("reference constructor is static".into());
    }
    let varargs = boolean(&f[17])?;
    if varargs
        && !descriptor
            .parameters()
            .last()
            .is_some_and(|p| p.descriptor().starts_with('['))
    {
        return Err("reference varargs selected ABI lacks final array".into());
    }
    let declaration = if f[18].is_empty() {
        if f[19..22].iter().any(|s| !s.is_empty()) || (owner.origin() == "SOURCE" && !constructor) {
            return Err("reference lost or fabricated original selected declaration".into());
        }
        None
    } else {
        if owner.origin() != "SOURCE" {
            return Err("CLASS reference fabricated a Source method".into());
        }
        let source = path(&f[18], sources)?;
        let position = span(&sources[&source], f, 19)?;
        let unit = parsed
            .entry(source.clone())
            .or_insert_with(|| crate::parser::parse_java_source(&sources[&source]));
        let id = unit
            .original_syntax
            .named_declaration_at(
                position,
                if constructor {
                    "constructor_declaration"
                } else {
                    "method_declaration"
                },
            )
            .cloned()
            .ok_or("reference selected Source method lacks genuine declaration")?;
        let caller = owner
            .source_declaration()
            .ok_or("reference Source target owner lacks declaration")?;
        if if constructor {
            !id.is_direct_constructor_of(caller)
        } else {
            !id.is_direct_method_of(caller)
        } {
            return Err("reference Source method belongs to another owner".into());
        }
        if !constructor && id.original_name() != f[14] {
            return Err("reference Source method name differs".into());
        }
        Some(id)
    };
    Ok(Some(VerifiedMethodReferenceSelection {
        source: row.source.clone(),
        site: row.site.clone(),
        qualifier,
        qualifier_kind: f[8].clone(),
        qualifier_tree: f[9].clone(),
        qualifier_type,
        qualifier_descriptor: f[11].clone(),
        mode: f[7].clone(),
        owner,
        kind: f[13].clone(),
        name: f[14].clone(),
        descriptor: f[15].clone(),
        modifiers,
        varargs,
        declaration,
        lexical_owner,
        parent,
        factory: None,
        factory_frontier: "UNVERIFIED_ORIGINAL_FACTORY".into(),
        target_type: row.target_graph.clone(),
    }))
}

pub(super) fn attach(
    rows: &mut [OwnedFunctionalSelection],
    frames: Vec<Vec<String>>,
    summary: Option<Vec<String>>,
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<(), String> {
    if let Some(f) = summary {
        let count = rows
            .iter()
            .filter(|r| r.site.kind() == FunctionalSiteKind::MethodReference)
            .count();
        let selected = frames
            .iter()
            .filter(|f| f.get(24).is_some_and(|s| s == "SELECTED"))
            .count();
        if f.len() != 4
            || f[0].parse::<usize>().ok() != Some(count)
            || frames.len() != count
            || f[1].parse::<usize>().ok() != Some(selected)
            || f[2].parse::<usize>().ok() != Some(count - selected)
            || f[3] != "PUBLIC_JAVAC_ORIGINAL_METHOD_REFERENCE_EPOCH_V1"
        {
            return Err("incomplete original method reference epoch".into());
        }
    } else if !frames.is_empty() {
        return Err("selected references lack terminal epoch".into());
    }
    let mut seen = BTreeSet::new();
    for f in frames {
        if !(f.len() == 26 && f[23] == "PUBLIC_JAVAC_ORIGINAL_METHOD_REFERENCE_SELECTION_V1"
            || f.len() == 30 && f[23] == "PUBLIC_JAVAC_ORIGINAL_METHOD_REFERENCE_SELECTION_V2")
        {
            return Err("invalid selected reference frame schema/proof".into());
        }
        let source = path(&f[0], sources)?;
        let position = span(&sources[&source], &f, 1)?;
        if !seen.insert((source.clone(), position.start(), position.end())) {
            return Err("duplicate selected reference frame".into());
        }
        let row = rows
            .iter_mut()
            .find(|r| {
                r.source == source
                    && r.site.source_span() == position
                    && r.site.kind() == FunctionalSiteKind::MethodReference
            })
            .ok_or("reference selection lacks exact original site")?;
        row.reference = selected(&f, row, sources, parsed)?;
    }
    // Legacy captured packets without sidecars remain historical metadata.
    // Every producer-exported sidecar must match once; none becomes POSITIVE
    // functional execution merely by having a selected referenced member.
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn genuine_references_keep_selected_members_and_reject_partial_or_forged_epochs() {
        let root = std::env::temp_dir().join(format!(
            "reference-selection-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let source = root.join("ReferenceProbe.java");
        std::fs::write(
            &source,
            r#"import java.util.function.*;
public class ReferenceProbe {
 public ReferenceProbe(String text){}
 static final Function<String,Integer> PARSE=Integer::parseInt;
 static final Function<String,java.io.File> FILE=java.io.File::new;
 static final Function<String,java.nio.file.Path> PATH=java.nio.file.Paths::get;
 static final java.util.Comparator<Integer> COMPARE=Integer::compareTo;
 static final Function<String,ReferenceProbe> CREATE=ReferenceProbe::new;
 static final IntFunction<int[]> ARRAY=int[]::new;
 public ReferenceProbe append(String value){ return this; }
 public ReferenceProbe append(Integer value){ return this; }
 Consumer<String> bound(){ return this::append; }
 Consumer<String> bound(int ignored){ return this::append; }
 Function<String,String> parameter(String target){ return target::concat; }
 static void sink(Function<String,Integer> value){}
 void twins(){sink(Integer::parseInt);sink(Integer::parseInt);}
}"#,
        )
        .unwrap();
        let jdk = std::env::var_os("JAVA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
        let env = VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
            jdk_home: jdk,
            source_files: vec![source.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("original"),
        })
        .unwrap();
        let observations = env.functional_observations();
        assert_eq!(observations.len(), 11);
        assert_eq!(
            observations
                .iter()
                .filter(|o| o.selected_reference().is_some())
                .count(),
            10
        );
        assert!(
            env.functional_inventory().unwrap().is_empty(),
            "selected refs do not grant functional execution"
        );
        let find = |expression: &str| {
            observations
                .iter()
                .find(|o| o.original_site().original_expression() == expression)
                .unwrap()
                .selected_reference()
                .unwrap()
        };
        let parse = find("Integer::parseInt");
        assert_eq!(parse.owner().component_binary(), "java.lang.Integer");
        assert_eq!(parse.name(), "parseInt");
        assert_eq!(parse.descriptor(), "(Ljava/lang/String;)I");
        assert!(parse.modifiers().iter().any(|m| m == "STATIC"));
        assert_eq!(parse.qualifier_element_kind(), "CLASS");
        let constructor = find("ReferenceProbe::new");
        assert_eq!(constructor.kind(), "CONSTRUCTOR");
        assert_eq!(constructor.mode(), "NEW");
        assert!(constructor.source_declaration().is_some());
        let bound = find("this::append");
        assert_eq!(bound.qualifier_element_kind(), "FIELD");
        assert_eq!(bound.descriptor(), "(Ljava/lang/String;)LReferenceProbe;");
        assert!(bound.source_declaration().is_some());
        assert_eq!(
            bound.owner().source_declaration(),
            bound.lexical_owner().source_declaration()
        );
        assert_eq!(find("target::concat").qualifier_element_kind(), "PARAMETER");
        assert!(find("java.nio.file.Paths::get").is_varargs());
        assert_eq!(
            find("Integer::compareTo").descriptor(),
            "(Ljava/lang/Integer;)I"
        );
        let selected = observations
            .iter()
            .filter_map(|o| o.selected_reference())
            .collect::<Vec<_>>();
        assert_eq!(selected.iter().filter(|r| r.factory().is_some()).count(), 8);
        assert_eq!(
            selected
                .iter()
                .filter(|r| r.factory().is_some_and(|f| f.uses_empty_varargs_adapter()))
                .count(),
            1
        );
        let bound = selected
            .iter()
            .filter(|r| r.original_site().original_expression() == "this::append")
            .map(|r| r.factory().unwrap().site().method_descriptor())
            .collect::<BTreeSet<_>>();
        assert_eq!(
            bound,
            BTreeSet::from([
                "()Ljava/util/function/Consumer;",
                "(I)Ljava/util/function/Consumer;"
            ])
        );
        assert!(
            selected
                .iter()
                .filter(|r| r.factory().is_none())
                .all(|r| !r.factory_frontier().is_empty())
        );
        // The adapter receipt must authenticate empty-array behavior, not
        // merely its selected target and synthetic method display name.
        let path = find("java.nio.file.Paths::get");
        let factory = path.factory().unwrap();
        let epoch = env.functional_selections.as_ref().unwrap();
        let binary = path.lexical_owner().component_binary();
        let original = &epoch.classes[binary];
        assert_eq!(factory.class_sha256(), sha(original));
        let class = classfile::parse(original).unwrap();
        let classfile::BootstrapArgument::MethodHandle(target) =
            &factory.dynamic().bootstrap().arguments()[1]
        else {
            panic!()
        };
        let method = class
            .methods()
            .iter()
            .find(|m| {
                m.name() == target.member().name() && m.descriptor() == target.member().descriptor()
            })
            .unwrap();
        let code = method.code().unwrap().bytes();
        let offsets = original
            .windows(code.len())
            .enumerate()
            .filter_map(|(i, v)| (v == code).then_some(i))
            .collect::<Vec<_>>();
        assert_eq!(offsets.len(), 1);
        assert_eq!(code[1], 0x03);
        let mut changed = original.to_vec();
        changed[offsets[0] + 1] = 0x04;
        let mut classes = epoch.classes.clone();
        classes.insert(binary.into(), changed.into());
        let mut altered_rows = epoch.rows.clone();
        bind_factories(&mut altered_rows, &classes).unwrap();
        let altered_path = altered_rows
            .iter()
            .find(|r| r.site == *path.original_site())
            .unwrap()
            .reference
            .as_ref()
            .unwrap();
        assert!(
            altered_path.factory().is_none(),
            "nonempty varargs tail received an empty-tail proof"
        );
        let frames = env
            .observations
            .lines()
            .filter(|l| {
                l.starts_with("FUNCTIONAL_REFERENCE_SELECTION_V1\t")
                    || l.starts_with("FUNCTIONAL_REFERENCE_SELECTION_V2\t")
            })
            .map(|l| {
                l.split('\t')
                    .skip(1)
                    .map(decode64)
                    .collect::<Result<Vec<_>, _>>()
                    .unwrap()
            })
            .collect::<Vec<_>>();
        let summary = env
            .observations
            .lines()
            .find(|l| l.starts_with("FUNCTIONAL_REFERENCE_EPOCH_V1\t"))
            .unwrap()
            .split('\t')
            .skip(1)
            .map(decode64)
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        let check = |frames: Vec<Vec<String>>, summary: Option<Vec<String>>| {
            let mut rows = env.functional_selections.as_ref().unwrap().rows.clone();
            for row in &mut rows {
                row.reference = None;
            }
            let mut parsed = env
                .sources
                .iter()
                .map(|(p, s)| (p.clone(), crate::parser::parse_java_source(s)))
                .collect();
            attach(&mut rows, frames, summary, &env.sources, &mut parsed)
        };
        check(frames.clone(), Some(summary.clone())).unwrap();
        // A selected member may outlive an unsupported/unnameable SAM typing
        // observation. Retain metadata; never manufacture a compilable target.
        let mut opaque=epoch.rows.clone();
        for row in &mut opaque {row.target_graph=None;row.reference=None;}
        let mut parsed=env.sources.iter().map(|(p,s)|(p.clone(),crate::parser::parse_java_source(s))).collect();
        attach(&mut opaque,frames.clone(),Some(summary.clone()),&env.sources,&mut parsed).unwrap();
        bind_factories(&mut opaque,&epoch.classes).unwrap();
        let reference=opaque.iter().filter_map(|r|r.reference.as_ref()).find(|r|r.factory().is_some()).unwrap();
        assert!(reference.target_type().is_none());
        assert!(crate::jvm_source_members::SourceMemberPlan::default().add_reference(reference,
            reference.lexical_owner().source_declaration().unwrap(),reference.original_site().original_source()).unwrap().is_none());
        for (axis, value) in [
            (3, "different::expression"),
            (7, "NEW"),
            (11, "Ljava/lang/Object;"),
            (14, "parseLong"),
            (15, "not-an-ABI"),
            (16, "FORGED"),
            (17, "true"),
            (23, "UNKNOWN"),
            (24, "UNKNOWN"),
        ] {
            let mut altered = frames.clone();
            altered[0][axis] = value.into();
            assert!(
                check(altered, Some(summary.clone())).is_err(),
                "accepted forged reference axis {axis}"
            );
        }
        let mut duplicate = frames.clone();
        duplicate.push(frames[0].clone());
        assert!(check(duplicate, Some(summary.clone())).is_err());
        assert!(check(frames[1..].to_vec(), Some(summary.clone())).is_err());
        assert!(check(frames.clone(), None).is_err());
        let mut count = summary;
        count[0] = "0".into();
        assert!(check(frames, Some(count)).is_err());
        env.validate_unchanged().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
}
