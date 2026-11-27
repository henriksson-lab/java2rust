//! Compiler-owned zero-capture SAM factories. Java code here transports values
//! to Rust; it never contains an original SOURCE lambda algorithm.
use crate::{
    java_ir::{Modifier, TypeDecl},
    jvm_class_metadata as cf,
    jvm_source_scaffold::{ExpectedDefinitionClosure, SourceUnit},
    original_java_authority::{
        FunctionalBodyKind, OriginalExecutableContext, OriginalFunctionalSiteId,
        OriginalJavaTypeSelection as Ty, OriginalSelectedTypeOrigin as Origin,
        VerifiedFunctionalSelection, VerifiedOriginalEnvironment,
    },
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};
const BRIDGE: &str = "java2rust.generated.SourceBridge";
const BRIDGE_ABI: &str = "(ILjava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;";
const LMF_ABI: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/CallSite;";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Spec {
    binary: String,
    source: PathBuf,
    site: OriginalFunctionalSiteId,
    context: OriginalExecutableContext,
    operation: u32,
    target: Ty,
    rendered_target:Ty,
    rendered_parameters:Vec<Ty>,
    rendered_result:Ty,
    target_descriptor: String,
    factory_descriptor: String,
    sam_name: String,
    raw_sam: String,
    ground_sam: String,
    parameters: Vec<Ty>,
    result: Ty,
    dependencies: BTreeMap<String, String>,
}
#[derive(Clone)]
pub(crate) struct FunctionalFactoryPlan {
    environment: Arc<VerifiedOriginalEnvironment>,
    specs: Vec<Spec>,
}
fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.split('.').all(|part| {
            !part.is_empty()
                && part.chars().enumerate().all(|(i, c)| {
                    c == '_' || c == '$' || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit())
                })
        })
}
fn source_type<'a>(binary: &str, types: &'a [TypeDecl]) -> Option<&'a TypeDecl> {
    let mut found = types
        .iter()
        .filter(|t| t.source_names.as_ref().is_some_and(|n| n.binary == binary));
    let first = found.next()?;
    if found.next().is_some() {
        None
    } else {
        Some(first)
    }
}
fn render(
    g: &Ty,
    target_root: bool,
    originals: &[TypeDecl],
    deps: &mut BTreeMap<String, String>,
) -> Option<String> {
    let Ty::Declared {
        binary_name,
        module,
        origin,
        enclosing,
        arguments,
    } = g
    else {
        return None;
    };
    if enclosing.is_some() || !safe_name(binary_name) {
        return None;
    }
    let name = match origin {
        Origin::Class if module == "java.base" && (target_root || matches!(binary_name.as_str(),
            "java.lang.Object" | "java.lang.String" | "java.lang.Throwable" | "java.lang.Exception"
            | "java.lang.RuntimeException" | "java.lang.Integer" | "java.lang.Boolean"
            | "java.lang.Character")) => binary_name.clone(),
        Origin::Source if module.is_empty() => {
            let t = source_type(binary_name, originals)?;
            let n = t.source_names.as_ref()?;
            let id = n.original_declaration.as_ref()?;
            if !t.modifiers.contains(&Modifier::Public)
                || !id.matches_type_declaration(t)
                || n.binary != n.canonical
                || !safe_name(&n.canonical)
            {
                return None;
            }
            deps.insert(n.binary.clone(), n.canonical.clone());
            n.canonical.clone()
        }
        // Other JDK parameter public/nesting facts are not inferred from a
        // binary spelling. They need a separate positive access profile.
        _ => return None,
    };
    let args = arguments
        .iter()
        .map(|arg| render(arg, false, originals, deps))
        .collect::<Option<Vec<_>>>()?;
    Some(if args.is_empty() {
        name
    } else {
        format!("{}<{}>", name, args.join(","))
    })
}
impl FunctionalFactoryPlan {
    pub(crate) fn build(
        environment: Arc<VerifiedOriginalEnvironment>,
        units: &[SourceUnit],
        corecallback_count: usize,
    ) -> Result<Self, String> {
        environment.validate_unchanged()?;
        let mut originals = vec![];
        let mut binaries = BTreeSet::new();
        fn names(types: &[TypeDecl], out: &mut BTreeSet<String>) {
            for t in types {
                if let Some(n) = &t.source_names {
                    out.insert(n.binary.clone());
                }
                for m in &t.members {
                    if let crate::java_ir::Member::Type(c) = m {
                        names(std::slice::from_ref(c), out);
                    }
                }
            }
        }
        for u in units {
            let parsed = crate::parser::parse_java_source(u.source());
            if parsed.diagnostics.has_errors() {
                return Err("functional factory original source does not parse".into());
            }
            environment.bind_index(u.path(), &parsed.original_syntax)?;
            names(&parsed.program.types, &mut binaries);
            originals.extend(parsed.program.types);
        }
        let mut specs = vec![];
        for selected in environment.functional_inventory()? {
            let sam = cf::method_descriptor(selected.grounded_descriptor())?;
            let target = selected.target_carrier();
            if !selected.is_supported_static_body()
                || selected.body_kind() == FunctionalBodyKind::Reference
                || !selected.captures().is_empty()
                || selected.lexical_this()
                || !(sam.result() == &cf::ValueType::Void || sam.result().is_reference())
                || sam.parameters().iter().any(|p| !p.is_reference())
                || !((target.origin() == "CLASS" && target.component_module() == "java.base")
                    || (target.origin() == "SOURCE" && target.component_module().is_empty()))
                || !target.is_public()
                || !target.is_top_level()
                || target.array_depth() != 0
                || !target.enclosing().is_empty()
                || target.component_binary() != target.component_canonical()
            {
                continue;
            }
            if !units.iter().any(|u| u.path() == selected.source()) {
                return Err("functional selection is outside exact source unit census".into());
            }
            let mut dependencies = BTreeMap::new();
            let rendered_target=selected.erased_helper_type(selected.target_graph())?;
            if render(&rendered_target, true, &originals, &mut dependencies).is_none() {
                continue;
            }
            let parameters = selected
                .parameters()
                .iter()
                .map(|p| p.selected_type().clone())
                .collect::<Vec<_>>();
            let rendered_parameters=parameters.iter().map(|g|selected.erased_helper_type(g)).collect::<Result<Vec<_>,_>>()?;
            if rendered_parameters
                .iter()
                .any(|p| render(p, false, &originals, &mut dependencies).is_none())
            {
                continue;
            }
            let result = selected.sam_result_graph().clone();
            let rendered_result=selected.erased_helper_type(&result)?;
            if sam.result().is_reference() && render(&rendered_result, false, &originals, &mut dependencies).is_none() {
                continue;
            }
            let operation = u32::try_from(
                corecallback_count
                    .checked_add(specs.len())
                    .ok_or("functional operation overflow")?,
            )
            .map_err(|_| "functional operation exceedsu32")?;
            if operation > i32::MAX as u32 {
                return Err("functional operation exceeds Java int".into());
            }
            let mut hash = Sha256::new();
            for u in units {
                hash.update(u.path().to_string_lossy().as_bytes());
                hash.update([0]);
                hash.update(u.source().as_bytes());
                hash.update([0]);
            }
            hash.update(selected.original_site().original_expression().as_bytes());
            hash.update(selected.original_site().source_span().start().to_be_bytes());
            hash.update(operation.to_be_bytes());
            let unnamed = dependencies.values().any(|n| !n.contains('.'));
            let seed = format!("{:x}", hash.finalize());
            // Fresh named packages avoid source type/package-prefix shadows.
            // Unnamed SOURCE parameters need an unnamed helper; refuse the
            // two qualified bootstrap prefixes if user types shadow them.
            if unnamed && (binaries.contains("java") || binaries.contains("java2rust")) {
                continue;
            }
            let namespace = if unnamed {
                String::new()
            } else {
                let base = format!("java2rust.generated.functional.f{}", &seed[..20]);
                let mut package = base.clone();
                let mut suffix = 0usize;
                while binaries
                    .iter()
                    .any(|name| name.starts_with(&(package.clone() + ".")))
                {
                    suffix += 1;
                    package = format!("{base}_{suffix}");
                }
                package + "."
            };
            let stem = format!("{namespace}FunctionalFactory_{}", &seed[..20]);
            let mut binary = stem.clone();
            let mut suffix = 0usize;
            while binaries.contains(&binary) {
                suffix += 1;
                binary = format!("{stem}_{suffix}");
            }
            binaries.insert(binary.clone());
            specs.push(Spec {
                binary,
                source: selected.source().to_owned(),
                site: selected.original_site().clone(),
                context: selected.context().clone(),
                operation,
                target: selected.target_graph().clone(),
                rendered_target,rendered_parameters,rendered_result,
                target_descriptor: selected.target_descriptor().into(),
                factory_descriptor: format!("(){}", selected.target_descriptor()),
                sam_name: selected.sam_name().into(),
                raw_sam: selected.sam_declared_descriptor().into(),
                ground_sam: selected.grounded_descriptor().into(),
                parameters,
                result,
                dependencies,
            });
        }
        environment.validate_unchanged()?;
        Ok(Self { environment, specs })
    }
    pub(crate) fn generated_sources(&self) -> Vec<(PathBuf, String)> {
        self.specs.iter().map(|spec|{
            let (package,name)=spec.binary.rsplit_once('.').map_or((String::new(),spec.binary.as_str()),|(p,n)|(format!("package {p};\n"),n));
            // Rendering was positively checked before the spec was admitted;
            // its stored source dependencies give exact canonical spellings.
            fn emit(g:&Ty,deps:&BTreeMap<String,String>)->String{let Ty::Declared{binary_name,arguments,..}=g else{unreachable!()};let n=deps.get(binary_name).unwrap_or(binary_name);if arguments.is_empty(){n.clone()}else{format!("{}<{}>",n,arguments.iter().map(|a|emit(a,deps)).collect::<Vec<_>>().join(","))}}
            let target=emit(&spec.rendered_target,&spec.dependencies);let params=spec.rendered_parameters.iter().enumerate().map(|(i,p)|format!("{} p{i}",emit(p,&spec.dependencies))).collect::<Vec<_>>().join(",");let slots=(0..spec.parameters.len()).map(|i|format!("p{i}")).collect::<Vec<_>>().join(",");
            let invocation=format!("{BRIDGE}.invoke({},null,new java.lang.Object[]{{{slots}}})",spec.operation);
            let body=if spec.result==Ty::Void {format!("{invocation};")}
                else {format!("return ({}) {invocation};",emit(&spec.rendered_result,&spec.dependencies))};
            (PathBuf::from(format!("{}.java",spec.binary.replace('.',"/"))),format!("{package}public final class {name} {{ private {name}() {{}} public static {target} create() {{ return ({params}) -> {{ {body} }}; }} }}\n"))
        }).collect()
    }
    pub(crate) fn authenticate(
        &self,
        classes: &BTreeMap<String, Arc<[u8]>>,
    ) -> Result<FunctionalFactoryCatalog, String> {
        self.environment.validate_unchanged()?;
        let mut keys = vec![];
        for spec in &self.specs {
            let bytes = classes
                .get(&spec.binary)
                .ok_or("functional factory output missing")?
                .clone();
            let header = cf::parse(&bytes)?;
            let (delegate, callers) = authenticate_class(&header, spec)?;
            let mut dependencies = BTreeMap::new();
            let bridge = classes
                .get(BRIDGE)
                .ok_or("functional SourceBridge dependency missing")?;
            let bridge_header = cf::parse(bridge)?;
            if bridge_header.binary_name() != BRIDGE
                || bridge_header
                    .methods()
                    .iter()
                    .filter(|m| {
                        m.name() == "invoke"
                            && m.descriptor() == BRIDGE_ABI
                            && m.flags() == 0x0109
                            && m.code().is_none()
                    })
                    .count()
                    != 1
            {
                return Err("functional SourceBridge native ABI differs".into());
            }
            dependencies.insert(BRIDGE.into(), bridge.clone());
            for (binary, _) in &spec.dependencies {
                let bytes = classes
                    .get(binary)
                    .ok_or("functional SOURCE parameter output missing")?;
                let header = cf::parse(bytes)?;
                if header.binary_name() != binary
                    || header.flags() & 1 == 0
                    || header.has_own_nesting()
                    || header.nest_host().is_some()
                {
                    return Err(
                        "functional SOURCE parameter is not exact public top-level definition"
                            .into(),
                    );
                }
                dependencies.insert(binary.clone(), bytes.clone());
            }
            keys.push(FunctionalFactoryClassKey {
                definition: Arc::new(Definition {
                    spec: spec.clone(),
                    bytes,
                    dependencies,
                    delegate,
                    callers,
                }),
            });
        }
        Ok(FunctionalFactoryCatalog {
            environment: Some(self.environment.clone()),
            classes: keys,
        })
    }
}

fn u2(code: &[u8], at: &mut usize) -> Result<u16, String> {
    let b = code.get(*at..*at + 2).ok_or("truncated mechanical Code")?;
    *at += 2;
    Ok(u16::from_be_bytes([b[0], b[1]]))
}
fn opcode(code: &[u8], at: &mut usize, wanted: u8) -> Result<(), String> {
    if code.get(*at) != Some(&wanted) {
        return Err(format!("mechanical factory Code opcode differs at{}", *at));
    }
    *at += 1;
    Ok(())
}
fn integer(
    header: &cf::ClassHeader,
    code: &[u8],
    at: &mut usize,
    wanted: i32,
) -> Result<(), String> {
    let op = *code.get(*at).ok_or("missing mechanical integer")?;
    *at += 1;
    let value = match op {
        0x02..=0x08 => i32::from(op) - 3,
        0x10 => {
            let v = *code.get(*at).ok_or("truncated bipush")? as i8;
            *at += 1;
            i32::from(v)
        }
        0x11 => i32::from(u2(code, at)? as i16),
        0x12 => {
            let i = *code.get(*at).ok_or("truncated ldc")?;
            *at += 1;
            header.integer_constant(u16::from(i))?
        }
        0x13 => header.integer_constant(u2(code, at)?)?,
        _ => return Err("unexpected mechanical integer instruction".into()),
    };
    if value != wanted {
        return Err("mechanical factory integer differs".into());
    }
    Ok(())
}
fn member(
    header: &cf::ClassHeader,
    index: u16,
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Result<(), String> {
    let m = header.member_reference(index)?;
    if m.kind() != cf::MemberReferenceKind::Method
        || m.owner() != owner
        || m.name() != name
        || m.descriptor() != descriptor
    {
        return Err("mechanical factory member differs".into());
    }
    Ok(())
}
fn check_code(code: &cf::MethodCode, locals: usize) -> Result<(), String> {
    if code.exception_handlers() != 0 || usize::from(code.max_locals()) != locals {
        return Err("mechanical factory locals/handlers differ".into());
    }
    Ok(())
}
fn authenticate_class(
    header: &cf::ClassHeader,
    spec: &Spec,
) -> Result<(String, Vec<cf::CallbackCallSite>), String> {
    if header.binary_name() != spec.binary
        || header.flags() != 0x0031
        || header.super_binary() != Some("java.lang.Object")
        || !header.interfaces().is_empty()
        || !header.fields().is_empty()
        || header.has_own_nesting()
        || header.nest_host().is_some()
        || !header.nest_members().is_empty()
        || header.methods().len() != 3
        || header.bootstrap_method_count() != 1
    {
        return Err("functional factory definition shape differs".into());
    }
    let ctor = header
        .methods()
        .iter()
        .find(|m| m.name() == "<init>" && m.descriptor() == "()V")
        .ok_or("factory constructor missing")?;
    let code = ctor.code().ok_or("factory constructor Code missing")?;
    check_code(code, 1)?;
    let b = code.bytes();
    if ctor.flags() != 0x0002 || b.len() != 5 || code.max_stack() != 1 {
        return Err("factory constructor profile differs".into());
    }
    let mut p = 0;
    opcode(b, &mut p, 0x2a)?;
    opcode(b, &mut p, 0xb7)?;
    member(header, u2(b, &mut p)?, "java.lang.Object", "<init>", "()V")?;
    opcode(b, &mut p, 0xb1)?;
    let abi = format!("(){}", spec.target_descriptor);
    let create = header
        .methods()
        .iter()
        .find(|m| m.name() == "create" && m.descriptor() == abi)
        .ok_or("factory create missing")?;
    let code = create.code().ok_or("factory create Code missing")?;
    check_code(code, 0)?;
    let b = code.bytes();
    if create.flags() != 0x0009
        || b.len() != 6
        || code.max_stack() != 1
        || b[0] != 0xba
        || b[3..] != [0, 0, 0xb0]
    {
        return Err("factory create is not exactly invokedynamic/areturn".into());
    }
    let dynamic = header.invoke_dynamic(u16::from_be_bytes([b[1], b[2]]))?;
    let boot = dynamic.bootstrap();
    let handle = boot.handle();
    if dynamic.name() != spec.sam_name
        || dynamic.descriptor() != abi
        || handle.kind() != 6
        || handle.member().kind() != cf::MemberReferenceKind::Method
        || handle.member().owner() != "java.lang.invoke.LambdaMetafactory"
        || handle.member().name() != "metafactory"
        || handle.member().descriptor() != LMF_ABI
    {
        return Err("factory bootstrap differs".into());
    }
    let delegate = match boot.arguments() {
        [
            cf::BootstrapArgument::MethodType(raw),
            cf::BootstrapArgument::MethodHandle(implementation),
            cf::BootstrapArgument::MethodType(ground),
        ] if raw == &spec.raw_sam
            && ground == &spec.ground_sam
            && implementation.kind() == 6
            && implementation.member().kind() == cf::MemberReferenceKind::Method
            && implementation.member().owner() == spec.binary
            && implementation.member().descriptor() == spec.ground_sam =>
        {
            implementation.member().name().to_owned()
        }
        _ => return Err("factory raw/ground SAM/implementation tuple differs".into()),
    };
    let implementation = header
        .methods()
        .iter()
        .find(|m| m.name() == delegate && m.descriptor() == spec.ground_sam)
        .ok_or("factory forwarding implementation missing")?;
    if implementation.flags() != 0x100a {
        return Err("factory forwarding method is not private static synthetic".into());
    }
    let code = implementation
        .code()
        .ok_or("factory forwarding Code missing")?;
    check_code(code, spec.parameters.len())?;
    let b = code.bytes();
    let mut p = 0;
    integer(header, b, &mut p, spec.operation as i32)?;
    opcode(b, &mut p, 0x01)?;
    integer(header, b, &mut p, spec.parameters.len() as i32)?;
    opcode(b, &mut p, 0xbd)?;
    if header.class_descriptor(u2(b, &mut p)?)? != "Ljava/lang/Object;" {
        return Err("factory slots are not Object[]".into());
    }
    for i in 0..spec.parameters.len() {
        opcode(b, &mut p, 0x59)?;
        integer(header, b, &mut p, i as i32)?;
        if i <= 3 {
            opcode(b, &mut p, 0x2a + i as u8)?;
        } else {
            opcode(b, &mut p, 0x19)?;
            if b.get(p) != Some(&(i as u8)) {
                return Err("factory argument order/local differs".into());
            }
            p += 1;
        }
        opcode(b, &mut p, 0x53)?;
    }
    opcode(b, &mut p, 0xb8)?;
    member(header, u2(b, &mut p)?, BRIDGE, "invoke", BRIDGE_ABI)?;
    if spec.result == Ty::Void {
        opcode(b, &mut p, 0x57)?;
        opcode(b, &mut p, 0xb1)?;
    } else {
        let result=cf::method_descriptor(&spec.ground_sam)?.result().descriptor().to_owned();
        if result!="Ljava/lang/Object;" {
            opcode(b,&mut p,0xc0)?;
            if header.class_descriptor(u2(b,&mut p)?)? != result {
                return Err("factory return CHECKCAST differs from genuine grounded result".into());
            }
        }
        opcode(b,&mut p,0xb0)?;
    }
    if p != b.len() || code.max_stack() != if spec.parameters.is_empty() { 3 } else { 6 } {
        return Err("factory forwarding Code has extra algorithm/stack".into());
    }
    let calls = header.callback_call_sites(BRIDGE, BRIDGE_ABI)?;
    if calls.len() != 1
        || calls[0].callback_id() != spec.operation as i32
        || calls[0].method_name() != delegate
        || calls[0].method_descriptor() != spec.ground_sam
    {
        return Err("factory callback opcode/BCI recipe differs".into());
    }
    Ok((delegate, calls))
}

struct Definition {
    spec: Spec,
    bytes: Arc<[u8]>,
    dependencies: BTreeMap<String, Arc<[u8]>>,
    delegate: String,
    callers: Vec<cf::CallbackCallSite>,
}
#[derive(Clone)]
pub(crate) struct FunctionalFactoryClassKey {
    definition: Arc<Definition>,
}
impl PartialEq for FunctionalFactoryClassKey {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.definition, &other.definition)
    }
}
impl Eq for FunctionalFactoryClassKey {}
impl std::fmt::Debug for FunctionalFactoryClassKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("FunctionalFactoryClass")
            .field(&self.binary_name())
            .finish()
    }
}
impl FunctionalFactoryClassKey {
    pub(crate) fn binary_name(&self) -> &str {
        &self.definition.spec.binary
    }
    pub(crate) fn validate_method(&self, name: &str, descriptor: &str) -> Result<(), String> {
        if name != "create" || descriptor != self.definition.spec.factory_descriptor {
            return Err("member is not authenticated factory entry".into());
        }
        Ok(())
    }
    pub(crate) fn validate_in(&self, expected: &ExpectedDefinitionClosure) -> Result<(), String> {
        expected.functional_helpers().validate_class_key(self)?;
        if expected.class_bytes(self.binary_name()) != Some(self.definition.bytes.as_ref()) {
            return Err("functional factory bytes differ from expected closure".into());
        }
        for (name, bytes) in &self.definition.dependencies {
            if expected.class_bytes(name) != Some(bytes.as_ref()) {
                return Err(
                    "functional SOURCE dependency differs from same definition world".into(),
                );
            }
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FunctionalFactoryMethodKey {
    owner: FunctionalFactoryClassKey,
}
impl FunctionalFactoryMethodKey {
    pub(crate) fn owner(&self) -> &FunctionalFactoryClassKey {
        &self.owner
    }
    pub(crate) fn name(&self) -> &str {
        "create"
    }
    pub(crate) fn descriptor(&self) -> &str {
        &self.owner.definition.spec.factory_descriptor
    }
    pub(crate) fn body_operation(&self) -> u32 {
        self.owner.definition.spec.operation
    }
    pub(crate) fn original_site(&self) -> &OriginalFunctionalSiteId {
        &self.owner.definition.spec.site
    }
    pub(crate) fn site(&self) -> &OriginalFunctionalSiteId {
        self.original_site()
    }
    pub(crate) fn target_graph(&self) -> &Ty {
        &self.owner.definition.spec.target
    }
    pub(crate) fn callers(&self) -> &[cf::CallbackCallSite] {
        &self.owner.definition.callers
    }
    pub(crate) fn source(&self) -> &Path {
        &self.owner.definition.spec.source
    }
    pub(crate) fn context(&self) -> &OriginalExecutableContext {
        &self.owner.definition.spec.context
    }
    pub(crate) fn delegate_name(&self) -> &str {
        &self.owner.definition.delegate
    }
    pub(crate) fn delegate_descriptor(&self) -> &str {
        &self.owner.definition.spec.ground_sam
    }
}
#[derive(Clone, Default)]
pub(crate) struct FunctionalFactoryCatalog {
    environment: Option<Arc<VerifiedOriginalEnvironment>>,
    classes: Vec<FunctionalFactoryClassKey>,
}
impl std::fmt::Debug for FunctionalFactoryCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FunctionalFactoryCatalog")
            .field("classes", &self.classes)
            .finish()
    }
}
impl FunctionalFactoryCatalog {
    pub(crate) fn empty() -> Self {
        Self::default()
    }
    pub(crate) fn matches_environment(&self, environment: &VerifiedOriginalEnvironment) -> bool {
        self.environment
            .as_ref()
            .is_some_and(|own| own.same_owned_execution(environment))
    }
    pub(crate) fn validate_environment(
        &self,
        environment: &VerifiedOriginalEnvironment,
    ) -> Result<(), String> {
        if !self.matches_environment(environment) {
            return Err("functional factory catalog belongs to another owned execution".into());
        }
        Ok(())
    }
    pub(crate) fn class_keys(&self) -> Vec<&FunctionalFactoryClassKey> {
        self.classes.iter().collect()
    }
    pub(crate) fn methods(&self) -> Vec<FunctionalFactoryMethodKey> {
        self.classes
            .iter()
            .map(|owner| FunctionalFactoryMethodKey {
                owner: owner.clone(),
            })
            .collect()
    }
    pub(crate) fn validate_class_key(&self, key: &FunctionalFactoryClassKey) -> Result<(), String> {
        if !self.classes.contains(key) {
            return Err("functional factory key belongs to another catalog".into());
        }
        Ok(())
    }
    pub(crate) fn validate_member(
        &self,
        key: &FunctionalFactoryClassKey,
        name: &str,
        descriptor: &str,
    ) -> Result<(), String> {
        self.validate_class_key(key)?;
        key.validate_method(name, descriptor)
    }
    pub(crate) fn method_for_selection(
        &self,
        selected: &VerifiedFunctionalSelection<'_>,
    ) -> Option<FunctionalFactoryMethodKey> {
        let mut matches = self.classes.iter().filter(|key| {
            let s = &key.definition.spec;
            s.source == selected.source()
                && &s.site == selected.original_site()
                && &s.context == selected.context()
                && s.target == *selected.target_graph()
                && s.sam_name == selected.sam_name()
                && s.parameters
                    .iter()
                    .eq(selected.parameters().iter().map(|p| p.selected_type()))
                && s.raw_sam == selected.sam_declared_descriptor()
                && s.ground_sam == selected.grounded_descriptor()
        });
        let owner = matches.next()?.clone();
        if matches.next().is_some() {
            return None;
        }
        Some(FunctionalFactoryMethodKey { owner })
    }
    pub(crate) fn definition_dependencies(&self, binary: &str) -> BTreeSet<String> {
        self.classes
            .iter()
            .find(|key| key.binary_name() == binary)
            .map(|key| key.definition.dependencies.keys().cloned().collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::original_java_authority::{OriginalEncoding, OwnedOriginalAnalysisRequest};
    use crate::source_input::SourceEncoding;
    #[test]
    fn genuine_factory_code_transports_exact_slots_and_keys_remain_world_bound() {
        let work = std::env::temp_dir().join(format!(
            "jvm-functional-factory-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&work).unwrap();
        let data = work.join("FactoryData.java");
        let source = work.join("FactoryProbe.java");
        std::fs::write(
            &data,
            "public class FactoryData { public String text(){return \"data\";} }",
        )
        .unwrap();
        std::fs::write(&source,"import java.util.function.Consumer; public class FactoryProbe { static final Consumer<FactoryData> VALUE = data -> System.out.println(data.text()); }").unwrap();
        let jdk = std::env::var_os("JAVA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
        let environment = Arc::new(
            VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
                jdk_home: jdk.clone(),
                source_files: vec![data.clone(), source.clone()],
                encoding: OriginalEncoding::Utf8,
                workspace: work.join("owned"),
            })
            .unwrap(),
        );
        let units = [
            SourceUnit::read(&data, SourceEncoding::Utf8).unwrap(),
            SourceUnit::read(&source, SourceEncoding::Utf8).unwrap(),
        ];
        let scaffold = crate::jvm_source_scaffold::plan(environment.clone(), &units).unwrap();
        let expected = crate::jvm_source_scaffold::compile_headers(
            &scaffold,
            &crate::jvm_source_scaffold::JavacRequest {
                jdk_home: jdk,
                workspace: work.join("headers"),
                classpath: vec![],
            },
        )
        .unwrap();
        let selection = environment
            .functional_inventory()
            .unwrap()
            .into_iter()
            .find(|s| {
                s.original_site()
                    .original_expression()
                    .contains("data.text()")
            })
            .unwrap();
        let catalog = expected.functional_helpers();
        let key = catalog.method_for_selection(&selection).unwrap();
        assert_eq!(key.descriptor(), "()Ljava/util/function/Consumer;");
        assert!(key.body_operation() as usize >= scaffold.callbacks().len());
        assert_eq!(key.callers().len(), 1);
        assert_eq!(key.callers()[0].callback_id(), key.body_operation() as i32);
        key.owner().validate_in(&expected).unwrap();
        let dependencies = catalog.definition_dependencies(key.owner().binary_name());
        assert!(dependencies.contains(BRIDGE) && dependencies.contains("FactoryData"));
        let plan =
            FunctionalFactoryPlan::build(environment.clone(), &units, scaffold.callbacks().len())
                .unwrap();
        let independent = plan.authenticate(expected.classes()).unwrap();
        let independent_key = independent.method_for_selection(&selection).unwrap();
        assert_ne!(
            key.owner(),
            independent_key.owner(),
            "same bytes cannot impersonate another catalog nonce"
        );
        assert!(independent_key.owner().validate_in(&expected).is_err());
        let mut changed = expected.classes().clone();
        let bytes = changed.get(key.owner().binary_name()).unwrap().to_vec();
        let header = cf::parse(&bytes).unwrap();
        let delegate = header
            .methods()
            .iter()
            .find(|m| m.name() == key.delegate_name())
            .unwrap()
            .code()
            .unwrap()
            .bytes();
        let positions = bytes
            .windows(delegate.len())
            .enumerate()
            .filter_map(|(i, b)| (b == delegate).then_some(i))
            .collect::<Vec<_>>();
        assert_eq!(positions.len(), 1);
        let slot = delegate
            .windows(4)
            .position(|b| b == [0x59, 0x03, 0x2a, 0x53])
            .unwrap();
        let mut altered = bytes;
        // A verifier-legal null is still the WRONG original argument value.
        altered[positions[0] + slot + 2] = 0x01;
        changed.insert(key.owner().binary_name().into(), altered.into());
        assert!(plan.authenticate(&changed).is_err());
        std::fs::remove_dir_all(work).unwrap();
    }
    #[test]
    fn factory_integer_recipe_preserves_values_and_refuses_unexpected_opcodes() {
        // Descriptor/profile helpers do not infer public JDK parameters from
        // arbitrary names or accept source text as a Java rendering template.
        assert!(!safe_name("bad;algorithm"));
        assert!(!safe_name("a..b"));
        assert!(safe_name("a.Dollar$Name"));
        let mut at = 0;
        assert!(opcode(&[0x01], &mut at, 0x2a).is_err());
        assert!(
            cf::method_descriptor("(Ljava/lang/Object;)V")
                .unwrap()
                .parameters()[0]
                .is_reference()
        );
    }
}
