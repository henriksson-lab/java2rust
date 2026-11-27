//! Original classfile joins, not executable Source definitions or body grants.
use super::*;

const LMF: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/CallSite;";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct VerifiedReferenceFactory {
    site: VerifiedFunctionalFactorySite,
    class_sha256: String,
    dynamic: classfile::InvokeDynamic,
    empty_varargs_adapter: bool,
}
impl VerifiedReferenceFactory {
    pub(crate) fn site(&self) -> &VerifiedFunctionalFactorySite {
        &self.site
    }
    pub(crate) fn class_sha256(&self) -> &str {
        &self.class_sha256
    }
    pub(crate) fn dynamic(&self) -> &classfile::InvokeDynamic {
        &self.dynamic
    }
    pub(crate) fn uses_empty_varargs_adapter(&self) -> bool {
        self.empty_varargs_adapter
    }
}

fn selected_member(
    reference: &VerifiedMethodReferenceSelection,
    member: &classfile::ResolvedMemberReference,
) -> bool {
    member.owner() == reference.owner.component_binary()
        && member.name() == reference.name
        && member.descriptor() == reference.descriptor
}

fn empty_varargs_adapter(
    reference: &VerifiedMethodReferenceSelection,
    header: &classfile::ClassHeader,
    target: &classfile::ResolvedMethodHandle,
    ground: &str,
) -> Result<(), String> {
    if !reference.varargs
        || !reference.modifiers.iter().any(|m| m == "STATIC")
        || target.kind() != 6
        || target.member().owner() != header.binary_name()
    {
        return Err("implementation is neither selected member nor static varargs adapter".into());
    }
    let adapter = header
        .methods()
        .iter()
        .filter(|m| {
            m.name() == target.member().name() && m.descriptor() == target.member().descriptor()
        })
        .collect::<Vec<_>>();
    let [adapter] = adapter.as_slice() else {
        return Err("varargs adapter absent/ambiguous".into());
    };
    if adapter.flags() != 0x100a || adapter.descriptor() != ground {
        return Err("varargs adapter is not exact private static synthetic ground ABI".into());
    }
    let implementation = classfile::method_descriptor(adapter.descriptor())?;
    let selected = classfile::method_descriptor(&reference.descriptor)?;
    let (last, prefix) = selected
        .parameters()
        .split_last()
        .ok_or("varargs selected method lacks array")?;
    let array = last.descriptor();
    let component = array
        .strip_prefix('[')
        .filter(|s| s.starts_with('L') || s.starts_with('['))
        .ok_or("empty varargs adapter requires reference array component")?;
    let n = prefix.len();
    if n > 4
        || prefix != implementation.parameters()
        || selected.result() != implementation.result()
        || !prefix.iter().all(classfile::ValueType::is_reference)
        || !selected.result().is_reference()
    {
        return Err("varargs adapter needs unchanged reference prefix and result".into());
    }
    let code = adapter.code().ok_or("varargs adapter Code absent")?;
    let bytes = code.bytes();
    if code.max_stack() != u16::try_from(n + 1).map_err(|_| "varargs stack overflow")?
        || usize::from(code.max_locals()) != n
        || code.exception_handlers() != 0
        || bytes.len() != n + 8
        || bytes[..n] != (0..n).map(|i| 0x2a + i as u8).collect::<Vec<_>>()
        || bytes[n] != 0x03
        || bytes[n + 1] != 0xbd
        || bytes[n + 4] != 0xb8
        || bytes[n + 7] != 0xb0
    {
        return Err(
            "varargs adapter is not exact reference loads/zero/anewarray/invokestatic/areturn"
                .into(),
        );
    }
    let array_index = u16::from_be_bytes([bytes[n + 2], bytes[n + 3]]);
    let call_index = u16::from_be_bytes([bytes[n + 5], bytes[n + 6]]);
    let call = header.member_reference(call_index)?;
    if header.class_descriptor(array_index)? != component
        || !selected_member(reference, &call)
        || !matches!(
            call.kind(),
            classfile::MemberReferenceKind::Method
                | classfile::MemberReferenceKind::InterfaceMethod
        )
    {
        return Err("varargs adapter selected target or empty-array component differs".into());
    }
    Ok(())
}

fn implementation(
    row: &OwnedFunctionalSelection,
    reference: &VerifiedMethodReferenceSelection,
    header: &classfile::ClassHeader,
    site: &classfile::InvokeDynamicSite,
) -> Result<bool, String> {
    implementation_tuple(
        reference,
        header,
        site,
        &row.sam_name,
        &row.sam_declared,
        &row.sam_instantiated,
        &row.target_descriptor,
    )
}
fn implementation_tuple(
    reference: &VerifiedMethodReferenceSelection,
    header: &classfile::ClassHeader,
    site: &classfile::InvokeDynamicSite,
    sam_name: &str,
    sam_raw: &str,
    sam_ground: &str,
    target_descriptor: &str,
) -> Result<bool, String> {
    let dynamic = site.dynamic();
    let bootstrap = dynamic.bootstrap();
    let handle = bootstrap.handle();
    let member = handle.member();
    if handle.kind() != 6
        || member.owner() != "java.lang.invoke.LambdaMetafactory"
        || member.name() != "metafactory"
        || member.descriptor() != LMF
        || dynamic.name() != sam_name
    {
        return Err("factory is not the exact standard LMF/SAM name".into());
    }
    let [
        classfile::BootstrapArgument::MethodType(raw),
        classfile::BootstrapArgument::MethodHandle(target),
        classfile::BootstrapArgument::MethodType(ground),
    ] = bootstrap.arguments()
    else {
        return Err("factory lacks exact LMF tuple".into());
    };
    if raw != sam_raw || ground != sam_ground {
        return Err("factory SAM raw/ground tuple differs".into());
    }
    let is_static = reference.modifiers.iter().any(|m| m == "STATIC");
    let is_type = matches!(
        reference.qualifier_kind.as_str(),
        "CLASS" | "INTERFACE" | "ENUM" | "ANNOTATION_TYPE" | "TYPE_PARAMETER"
    );
    let capture = if reference.kind == "CONSTRUCTOR" || is_static || is_type {
        String::new()
    } else {
        reference.qualifier_descriptor.clone()
    };
    if dynamic.descriptor() != format!("({capture}){target_descriptor}") {
        return Err("factory receiver capture/target descriptor differs".into());
    }
    if selected_member(reference, target.member()) {
        let valid = if reference.kind == "CONSTRUCTOR" {
            target.kind() == 8 && target.member().kind() == classfile::MemberReferenceKind::Method
        } else if is_static {
            target.kind() == 6
        } else {
            matches!(
                (target.kind(), target.member().kind()),
                (5, classfile::MemberReferenceKind::Method)
                    | (9, classfile::MemberReferenceKind::InterfaceMethod)
            )
        };
        if !valid {
            return Err("factory selected member handle kind differs".into());
        }
        Ok(false)
    } else {
        if !capture.is_empty() {
            return Err("captured varargs adapter outside current profile".into());
        }
        empty_varargs_adapter(reference, header, target, ground)?;
        Ok(true)
    }
}

fn bind(
    row: &OwnedFunctionalSelection,
    reference: &VerifiedMethodReferenceSelection,
    classes: &BTreeMap<String, Arc<[u8]>>,
) -> Result<VerifiedReferenceFactory, String> {
    let binary = reference.lexical_owner.component_binary();
    let bytes = classes
        .get(binary)
        .ok_or("reference lexical owner class output missing")?;
    let header = classfile::parse(bytes)?;
    let (name, descriptor, candidates) = match row.context.as_ref() {
        Some(OriginalExecutableContext::FieldInitializer { field, span })
            if *span == row.site.source_span() =>
        {
            let fields = header
                .fields()
                .iter()
                .filter(|f| {
                    f.name() == field.original_name() && f.descriptor() == row.target_descriptor
                })
                .collect::<Vec<_>>();
            let [field] = fields.as_slice() else {
                return Err("direct reference initializer field absent/ambiguous".into());
            };
            if field.flags() & 0x18 != 0x18 {
                return Err("reference field anchor must be static final".into());
            }
            let mut stores = vec![];
            for method in header.methods().iter().filter(|m| m.code().is_some()) {
                for store in header.static_field_write_sites(method.name(), method.descriptor())? {
                    if store.member().owner() == binary
                        && store.member().name() == field.name()
                        && store.member().descriptor() == field.descriptor()
                    {
                        stores.push((
                            method.name().to_owned(),
                            method.descriptor().to_owned(),
                            store,
                        ));
                    }
                }
            }
            let [(name, descriptor, store)] = stores.as_slice() else {
                return Err("reference field has no unique original write".into());
            };
            if name != "<clinit>" || descriptor != "()V" {
                return Err("reference field store is outside class initializer".into());
            }
            (
                name.clone(),
                descriptor.clone(),
                vec![
                    store
                        .direct_factory()
                        .ok_or("reference field lacks direct factory flow")?
                        .clone(),
                ],
            )
        }
        Some(OriginalExecutableContext::NamedCallable(_)) => {
            let parent = reference
                .parent
                .as_ref()
                .ok_or("reference lacks pre-GEN parent ABI")?;
            if parent.nested_functional {
                return Err(
                    "reference inside another functional body needs its own GEN join".into(),
                );
            }
            let methods = header
                .methods()
                .iter()
                .filter(|m| m.name() == parent.name && m.descriptor() == parent.descriptor)
                .collect::<Vec<_>>();
            let [method] = methods.as_slice() else {
                return Err("reference original parent method absent/ambiguous".into());
            };
            if method.code().is_none()
                || (method.flags() & 8 != 0) != parent.modifiers.iter().any(|m| m == "STATIC")
            {
                return Err("reference original parent lacks matching Code/static role".into());
            }
            (
                parent.name.clone(),
                parent.descriptor.clone(),
                header.invoke_dynamic_sites(&parent.name, &parent.descriptor)?,
            )
        }
        _ => {
            return Err("reference context needs an additional original factory-flow proof".into());
        }
    };
    let matches = candidates
        .iter()
        .filter_map(|site| {
            implementation(row, reference, &header, site)
                .ok()
                .map(|adapter| (site, adapter))
        })
        .collect::<Vec<_>>();
    let [(site, adapter)] = matches.as_slice() else {
        return Err(
            "reference needs one uniquely matching actual LMF factory in its proven scope".into(),
        );
    };
    Ok(VerifiedReferenceFactory {
        site: VerifiedFunctionalFactorySite {
            owner: binary.into(),
            method: name,
            descriptor,
            bci: site.bci(),
            pool_index: site.pool_index(),
        },
        class_sha256: sha(bytes),
        dynamic: site.dynamic().clone(),
        empty_varargs_adapter: *adapter,
    })
}

pub(crate) fn bind_factories(
    rows: &mut [OwnedFunctionalSelection],
    classes: &BTreeMap<String, Arc<[u8]>>,
) -> Result<(), String> {
    for row in rows.iter_mut() {
        let Some(reference) = row.reference.as_ref() else {
            continue;
        };
        let result = bind(row, reference, classes);
        let reference = row.reference.as_mut().unwrap();
        match result {
            Ok(factory) => {
                reference.factory = Some(factory);
                reference.factory_frontier.clear();
            }
            Err(reason) => {
                reference.factory = None;
                reference.factory_frontier = reason;
            }
        }
    }
    let mut uses: BTreeMap<(String, String, String, u32), Vec<usize>> = BTreeMap::new();
    for (i, row) in rows.iter().enumerate() {
        if let Some(factory) = row.reference.as_ref().and_then(|r| r.factory.as_ref()) {
            let s = &factory.site;
            uses.entry((
                s.owner.clone(),
                s.method.clone(),
                s.descriptor.clone(),
                s.bci,
            ))
            .or_default()
            .push(i);
        }
    }
    for indices in uses.values().filter(|v| v.len() > 1) {
        for i in indices {
            let r = rows[*i].reference.as_mut().unwrap();
            r.factory = None;
            r.factory_frontier = "actual factory is claimed by multiple original sites".into();
        }
    }
    Ok(())
}

pub(crate) fn validate_compiled_factory(
    reference: &VerifiedMethodReferenceSelection,
    header: &classfile::ClassHeader,
    name: &str,
    descriptor: &str,
) -> Result<(), String> {
    let original = reference
        .factory()
        .ok_or("compiled reference factory lacks original LMF proof")?;
    if header.binary_name() != reference.lexical_owner.component_binary()
        || descriptor != original.dynamic.descriptor()
    {
        return Err("compiled factory moved original lexical owner or capture/target ABI".into());
    }
    let methods = header
        .methods()
        .iter()
        .filter(|m| m.name() == name)
        .collect::<Vec<_>>();
    let [method] = methods.as_slice() else {
        return Err("compiled Source factory absent/ambiguous".into());
    };
    if method.flags() != 0x000a || method.descriptor() != descriptor {
        return Err("compiled Source factory must be exact private static ABI".into());
    }
    let abi = classfile::method_descriptor(descriptor)?;
    let count = abi.parameters().len();
    let code = method.code().ok_or("compiled Source factory has no Code")?;
    let bytes = code.bytes();
    let start = match count {
        0 if bytes.len() == 6 && code.max_stack() == 1 && code.max_locals() == 0 => 0,
        1 if abi.parameters()[0].is_reference()
            && bytes.len() == 12
            && code.max_stack() == 2
            && code.max_locals() == 1 =>
        {
            if bytes[..3] != [0x2a, 0x59, 0xb8] || bytes[5] != 0x57 {
                return Err("bound factory receiver/null-check sequence differs".into());
            }
            let member = header.member_reference(u16::from_be_bytes([bytes[3], bytes[4]]))?;
            if member.kind() != classfile::MemberReferenceKind::Method
                || member.owner() != "java.util.Objects"
                || member.name() != "requireNonNull"
                || member.descriptor() != "(Ljava/lang/Object;)Ljava/lang/Object;"
            {
                return Err("bound factory null check differs from JDK requireNonNull".into());
            }
            6
        }
        _ => {
            return Err(
                "compiled Source factory is not the exact zero/one-capture language adapter".into(),
            );
        }
    };
    if code.exception_handlers() != 0
        || bytes[start] != 0xba
        || bytes[start + 3..start + 6] != [0, 0, 0xb0]
    {
        return Err("compiled Source factory contains unexpected Code/handlers".into());
    }
    let sites = header.invoke_dynamic_sites(name, descriptor)?;
    let [site] = sites.as_slice() else {
        return Err("compiled factory has no unique actual invokedynamic".into());
    };
    if site.bci() != start as u32 {
        return Err("compiled factory invokedynamic moved".into());
    }
    let [
        classfile::BootstrapArgument::MethodType(raw),
        _,
        classfile::BootstrapArgument::MethodType(ground),
    ] = original.dynamic.bootstrap().arguments()
    else {
        return Err("original LMF tuple incomplete".into());
    };
    let adapter = implementation_tuple(
        reference,
        header,
        site,
        original.dynamic.name(),
        raw,
        ground,
        &abi.result().descriptor(),
    )?;
    if adapter != original.empty_varargs_adapter {
        return Err("compiled factory changed original varargs adaptation".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires authenticated pinned CLI manifest and fresh external workspace"]
    fn all_pinned_cli_reference_factories_have_actual_original_joins() {
        let manifest = PathBuf::from(
            std::env::var_os("JAVA2RUST_REFERENCE_SOURCE_MANIFEST")
                .expect("pinned manifest required"),
        );
        let root = PathBuf::from(
            std::env::var_os("JAVA2RUST_REFERENCE_WORKSPACE").expect("fresh workspace required"),
        );
        std::fs::create_dir(&root).unwrap();
        let provenance: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&manifest).unwrap()).unwrap();
        let sources = provenance["sources"].as_array().unwrap();
        assert_eq!(sources.len(), 26);
        let mut files = vec![];
        for row in sources {
            let path = PathBuf::from(row["path"].as_str().unwrap());
            assert_eq!(
                sha(&std::fs::read(&path).unwrap()),
                row["raw_sha256"].as_str().unwrap()
            );
            assert_eq!(row["encoding"].as_str().unwrap(), "UTF-8");
            files.push(path);
        }
        let jdk = PathBuf::from(std::env::var_os("JAVA_HOME").expect("explicit JDK required"));
        let env = Arc::new(
            VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
                jdk_home: jdk,
                source_files: files,
                encoding: OriginalEncoding::Utf8,
                workspace: root.join("owned"),
            })
            .unwrap(),
        );
        let observations = env.functional_observations();
        let rows=observations.iter().filter(|o|o.original_site().kind()==FunctionalSiteKind::MethodReference).map(|o| {
            let reference=o.selected_reference();let factory=reference.and_then(|r|r.factory());
            serde_json::json!({"source":o.source(),"expression":o.original_site().original_expression(),
                "original_range":o.original_site().source_span().start()..o.original_site().source_span().end(),
                "member_owner":reference.map(|r|r.owner().component_binary()),
                "member_name":reference.map(|r|r.name()),"member_descriptor":reference.map(|r|r.descriptor()),
                "frontier":reference.map(|r|r.factory_frontier()),"matched":factory.is_some(),
                "factory_owner":factory.map(|f|f.site().owner()),"factory_parent":factory.map(|f|f.site().method_name()),
                "factory_parent_descriptor":factory.map(|f|f.site().method_descriptor()),"factory_bci":factory.map(|f|f.site().bci()),
                "original_class_sha256":factory.map(|f|f.class_sha256()),
                "empty_varargs_adapter":factory.is_some_and(|f|f.uses_empty_varargs_adapter())})
        }).collect::<Vec<_>>();
        let units = sources
            .iter()
            .map(|row| {
                crate::jvm_source_scaffold::SourceUnit::read(
                    row["path"].as_str().unwrap(),
                    crate::source_input::SourceEncoding::Utf8,
                )
                .unwrap()
            })
            .collect::<Vec<_>>();
        let headers = crate::jvm_source_scaffold::plan(env.clone(), &units).unwrap();
        let compiled = crate::jvm_source_scaffold::compile_headers(
            &headers,
            &crate::jvm_source_scaffold::JavacRequest {
                jdk_home: std::env::var_os("JAVA_HOME").unwrap().into(),
                workspace: root.join("source-headers"),
                classpath: vec![],
            },
        )
        .unwrap();
        let generated=compiled.source_members().references().iter().map(|key| {
            key.validate_in(&compiled).unwrap();
            serde_json::json!({"source":key.selection().source(),"expression":key.site().original_expression(),
                "owner":key.binary_name(),"method":key.name(),"descriptor":key.descriptor(),
                "original_target":key.selection().name(),"original_owner":key.selection().owner().component_binary()})
        }).collect::<Vec<_>>();
        std::fs::write(root.join("reference-factories.json"),serde_json::to_vec_pretty(&serde_json::json!({
            "scope":"original LMF and compiled Source language factories; not whole translation/parity", "references":rows,
            "source_factory_count":generated.len(),"source_factories":generated,
        })).unwrap()).unwrap();
        assert_eq!(rows.len(), 15);
        assert_eq!(
            generated.len(),
            15,
            "every production method reference needs an authenticated compiled Source factory"
        );
        assert!(
            rows.iter().all(|r| r["matched"] == true),
            "inspect reference-factories.json for unjoined production sites"
        );
        assert_eq!(
            rows.iter()
                .filter(|r| r["empty_varargs_adapter"] == true)
                .count(),
            1
        );
        env.validate_unchanged().unwrap();
    }
}
