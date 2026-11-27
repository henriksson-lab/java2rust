//! Exact-source JVM operation planning. All plans are partial until the root
//! compiler validates and registers the complete selected callback closure.
use crate::{
    execution_world::WorldPlan,
    java_ir::*,
    jvm_class_metadata::{self as classfile, ClassHeader, ConstantValue, ValueType},
    jvm_source_scaffold::ExpectedDefinitionClosure,
    original_java_authority::{
        ArgumentConversionKind, InvocationArity, InvocationMode, OriginalDeclarationId,
        OriginalExecutableContext, ReceiverRole, VerifiedExecutableSelection,
        VerifiedOriginalEnvironment,
    },
};
#[path = "jvm_functional_create_plan.rs"]
mod functional_create_ops;
#[path = "jvm_reference_create_plan.rs"]
mod reference_create_ops;
#[path = "jvm_method_reference_type.rs"]
mod method_reference_type;
fn functional_reference_type(input: &BodyInput<'_>, selected: &crate::original_java_authority::VerifiedFunctionalSelection<'_>, graph: &crate::original_java_authority::OriginalJavaTypeSelection) -> Result<JavaType,Frontier> {
    if input.provenance.is_none() || selected.context()!=input.context || selected.source()!=input.unit {
        return Err(Frontier::new("jvm_functional_type","functional type has another lexical scope"));
    }
    method_reference_type::project(input,graph)
}
#[path = "jvm_functional_body.rs"]
mod functional_body_ops;
#[path = "jvm_field_plan.rs"]
mod field_ops;
pub(crate) use field_ops::FieldPlan;
#[path = "jvm_conditional_plan.rs"]
mod conditional_ops;
#[path = "jvm_type_operation_plan.rs"]
mod type_operation_ops;
#[path = "jvm_string_concat_plan.rs"]
mod string_concat_ops;
pub(crate) use string_concat_ops::StringConcatPlan;
#[path = "jvm_boolean_demand.rs"]
mod boolean_ops;
pub(crate) use boolean_ops::BooleanDemandPlan;
#[path = "jvm_catch_plan.rs"]
mod catch_ops;
pub(crate) use catch_ops::{CatchPlan, CatchHandlerPlan};
#[path = "jvm_iteration_plan.rs"]
mod iteration_ops;
#[path = "jvm_constructor_argument_plan.rs"]
mod constructor_argument_ops;
pub(crate) use iteration_ops::IterationPlan;
pub(crate) use conditional_ops::{ConditionalPlan, ScalarConditionalPlan};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Frontier {
    code: &'static str,
    detail: String,
}
impl Frontier {
    pub(crate) fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
    pub(crate) fn code(&self) -> &'static str {
        self.code
    }
    pub(crate) fn detail(&self) -> &str {
        &self.detail
    }
}
impl From<String> for Frontier {
    fn from(detail: String) -> Self {
        Self::new("jvm_operation_proof", detail)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClassKey {
    descriptor: String,
    module: String,
    source_owner: Option<OriginalDeclarationId>,
    compiler_helper: Option<crate::jvm_cast_helpers::CastHelperClassKey>,
    functional_helper: Option<crate::jvm_functional_helpers::FunctionalFactoryClassKey>,
    array_literal_lookup: Option<String>,
}
impl ClassKey {
    pub(crate) fn descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn module(&self) -> &str {
        &self.module
    }
    pub(crate) fn source_owner(&self) -> Option<&OriginalDeclarationId> {
        self.source_owner.as_ref()
    }
    pub(crate) fn compiler_helper(&self) -> Option<&crate::jvm_cast_helpers::CastHelperClassKey> {
        self.compiler_helper.as_ref()
    }
    pub(crate) fn functional_helper(&self)->Option<&crate::jvm_functional_helpers::FunctionalFactoryClassKey> {
        self.functional_helper.as_ref()
    }
    pub(crate) fn is_compiler_helper(&self) -> bool {
        self.compiler_helper.is_some() || self.functional_helper.is_some()
    }
    pub(crate) fn functional_only(key: &crate::jvm_functional_helpers::FunctionalFactoryClassKey)->Self {
        Self {descriptor:format!("L{};",key.binary_name().replace('.',"/")),module:String::new(),
            source_owner:None,compiler_helper:None,functional_helper:Some(key.clone()),array_literal_lookup:None}
    }
    fn compiler_only(key: &crate::jvm_cast_helpers::CastHelperClassKey) -> Self {
        Self {
            descriptor: format!("L{};", key.binary_name().replace('.', "/")),
            module: String::new(),
            source_owner: None,
            compiler_helper: Some(key.clone()),
            functional_helper: None,
            array_literal_lookup: None,
        }
    }
    pub(crate) fn array_literal_lookup_name(&self) -> Option<&str> {
        self.array_literal_lookup.as_deref()
    }
    fn require_declared_owner(&self) -> Result<(), Frontier> {
        if self.array_literal_lookup.is_some() || self.binary_name().is_none() {
            return Err(Frontier::new("jvm_class_role", "literal-only array Class cannot authorize a member owner or allocation component"));
        }
        Ok(())
    }
    pub(crate) fn from_jdk_array_literal_selection(
        graph: &crate::original_java_authority::OriginalJavaTypeSelection,
        descriptor: &str,
    ) -> Result<Self, Frontier> {
        use crate::original_java_authority::{OriginalJavaTypeSelection as T, OriginalSelectedTypeOrigin as O};
        let mut component=graph; let mut rank=0;
        while let T::Array(inner)=component { rank+=1; component=inner; }
        let T::Declared { binary_name,module,origin:O::Class,enclosing:None,arguments }=component else {
            return Err(Frontier::new("jvm_class_literal_type", "array literal requires an originally selected JDK declared component; Source/primitive arrays remain unsupported"));
        };
        if rank==0 || rank>255 || module.is_empty() || binary_name.is_empty() || !arguments.is_empty()
            || binary_name.split('.').any(str::is_empty) || binary_name.contains(['[',';', '/']) {
            return Err(Frontier::new("jvm_class_literal_type", "invalid array literal component or rank"));
        }
        let expected=format!("{}L{};", "[".repeat(rank), binary_name.replace('.',"/"));
        if expected!=descriptor || !matches!(classfile::field_descriptor(descriptor), Ok(ValueType::Reference(_))) {
            return Err(Frontier::new("jvm_class_literal_type", "array literal graph/descriptor mismatch"));
        }
        Ok(Self { descriptor:expected, module:module.clone(),source_owner:None,compiler_helper:None,functional_helper:None,
            array_literal_lookup:Some(format!("{}L{};","[".repeat(rank),binary_name)) })
    }
    pub(crate) fn binary_name(&self) -> Option<String> {
        self.descriptor
            .strip_prefix('L')
            .and_then(|s| s.strip_suffix(';'))
            .map(|s| s.replace('/', "."))
    }
    pub(crate) fn sort_key(&self) -> String {
        format!(
            "{}|{}|{}",
            if self.array_literal_lookup.is_some() {
                "CLASS_LITERAL_ARRAY"
            } else if self.is_compiler_helper() {
                "COMPILER"
            } else if self.source_owner.is_some() {
                "SOURCE"
            } else {
                "CLASS"
            },
            self.module,
            self.descriptor
        )
    }
    fn platform(binary: &str, module: &str) -> Self {
        Self {
            descriptor: format!("L{};", binary.replace('.', "/")),
            module: module.into(),
            source_owner: None,
            compiler_helper: None,
            functional_helper: None,
            array_literal_lookup: None,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FieldKey {
    owner: ClassKey,
    name: String,
    descriptor: String,
    is_static: bool,
    is_final: bool,
    is_volatile: bool,
    original: Option<OriginalDeclarationId>,
    constant: Option<ConstantValue>,
}
impl FieldKey {
    pub(crate) fn owner(&self) -> &ClassKey {
        &self.owner
    }
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn original(&self) -> Option<&OriginalDeclarationId> {
        self.original.as_ref()
    }
    pub(crate) fn is_volatile(&self) -> bool { self.is_volatile }
    pub(crate) fn is_static(&self) -> bool {
        self.is_static
    }
    pub(crate) fn is_final(&self) -> bool {
        self.is_final
    }
    pub(crate) fn constant(&self) -> Option<&ConstantValue> {
        self.constant.as_ref()
    }
    pub(crate) fn value_type(&self) -> Result<ValueType, Frontier> {
        classfile::field_descriptor(&self.descriptor).map_err(Into::into)
    }
    pub(crate) fn sort_key(&self) -> String {
        format!(
            "{}|{}|{}",
            self.owner.sort_key(),
            self.name,
            self.descriptor
        )
    }
}
/// Positive original public-interface eligibility, distinct from the physical
/// Interface dispatch enum. Only a successful owned selected edge can mint it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PublicInterfaceReceipt {
    owner: ClassKey,
    name: String,
    descriptor: String,
    source_declaration: Option<OriginalDeclarationId>,
}
impl PublicInterfaceReceipt {
    fn selected(selected: VerifiedExecutableSelection<'_>, census: &MetadataCensus) -> Result<Option<Self>, Frontier> {
        if selected.invocation_mode()!=InvocationMode::Interface {return Ok(None);}
        if selected.target_nesting()!="TOP_LEVEL"
            || !selected.owner_modifiers().iter().any(|m|m=="PUBLIC")
            || !selected.modifiers().iter().any(|m|m=="PUBLIC")
            || selected.modifiers().iter().any(|m|m=="STATIC"||m=="PRIVATE") {
            return Err(Frontier::new("jvm_public_interface", "selected interface requires public top-level owner and public instance member"));
        }
        let (owner, declaration) = if selected.target_origin()=="CLASS"
            && selected.target_source_owner().is_none() && selected.target_module()=="java.base" {
            (ClassKey::platform(selected.target_binary_owner(),selected.target_module()),None)
        } else if selected.target_origin()=="SOURCE_DECLARED" && selected.target_module().is_empty() {
            let original=selected.target_source_owner().ok_or_else(||Frontier::new("jvm_public_interface","Source interface lacks original owner"))?;
            let declaration=selected.target_source_declaration().ok_or_else(||Frontier::new("jvm_public_interface","Source interface lacks original member"))?;
            let class=census.source(original).ok_or_else(||Frontier::new("jvm_public_interface","Source interface is outside expected definitions"))?;
            if class.original_owner.kind!=TypeKind::Interface || class.header.flags() & 0x0201 != 0x0201
                || class.header.has_own_nesting() || class.header.nest_host().is_some()
                || class.key.binary_name().as_deref()!=Some(selected.target_binary_owner())
                || !declaration.is_direct_method_of(original) {
                return Err(Frontier::new("jvm_public_interface","Source interface owner/header/declaration differs"));
            }
            let mut methods=class.original_owner.members.iter().filter_map(|member|match member {
                Member::Method(method) if declaration.matches_declaration_span(method.span)=>Some(method), _=>None });
            let method=methods.next().ok_or_else(||Frontier::new("jvm_public_interface","Source member absent from original owner"))?;
            if methods.next().is_some() || crate::parser::expression_identifier_name(selected.name())!=method.name {
                return Err(Frontier::new("jvm_public_interface","Source member identity differs"));
            }
            let mut headers=class.header.methods().iter().filter(|method|method.name()==selected.name()
                && method.descriptor()==selected.declared_erasure_descriptor());
            let header=headers.next().ok_or_else(||Frontier::new("jvm_public_interface","Source interface ABI absent from expected bytes"))?;
            if headers.next().is_some() || header.flags() & 0x0001 == 0 || header.flags() & 0x000a != 0 {
                return Err(Frontier::new("jvm_public_interface","Source interface ABI access differs"));
            }
            (class.key.clone(),Some(declaration.clone()))
        } else {
            return Err(Frontier::new("jvm_public_interface","interface requires an authenticated public java.base or exact Source definition"));
        };
        Ok(Some(Self {owner,name:selected.name().into(),descriptor:selected.declared_erasure_descriptor().into(),source_declaration:declaration}))
    }
    fn matches(&self, key:&MemberKey) -> bool {
        key.mode==InvocationMode::Interface && key.source_declaration==self.source_declaration
            && key.owner==self.owner && key.name==self.name && key.descriptor==self.descriptor
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MemberKey {
    owner: ClassKey,
    name: String,
    descriptor: String,
    mode: InvocationMode,
    source_declaration: Option<OriginalDeclarationId>,
    public_interface: Option<PublicInterfaceReceipt>,
    source_reference: Option<crate::jvm_source_members::SourceReferenceKey>,
}
impl MemberKey {
    pub(crate) fn source_reference(&self)->Option<&crate::jvm_source_members::SourceReferenceKey> {self.source_reference.as_ref()}
    pub(crate) fn validate_interface_receipt(&self) -> Result<(),Frontier> {
        match (&self.public_interface,self.mode) {
            (Some(receipt),InvocationMode::Interface) if receipt.matches(self)=>Ok(()),
            (None,mode) if mode!=InvocationMode::Interface=>Ok(()),
            _=>Err(Frontier::new("jvm_public_interface", "interface receipt does not match exact selected owner/module/member/descriptor and dispatch mode")),
        }
    }
    pub(crate) fn owner(&self) -> &ClassKey {
        &self.owner
    }
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn mode(&self) -> InvocationMode {
        self.mode
    }
    pub(crate) fn source_declaration(&self) -> Option<&OriginalDeclarationId> {
        self.source_declaration.as_ref()
    }
    pub(crate) fn sort_key(&self) -> String {
        format!(
            "{}|{}|{}|{:?}",
            self.owner.sort_key(),
            self.name,
            self.descriptor,
            self.mode
        )
    }
}
#[derive(Debug, Clone)]
struct SourceClass {
    original_owner: TypeDecl,
    original_owner_with_value_origins: TypeDecl,
    key: ClassKey,
    header: ClassHeader,
    fields: Vec<(FieldDecl, FieldKey)>,
}
#[derive(Debug, Clone)]
pub(crate) struct MetadataCensus {
    classes: Vec<SourceClass>,
    original_units: Vec<crate::jvm_source_scaffold::SourceUnit>,
    helpers: crate::jvm_cast_helpers::CastHelperCatalog,
    functional_helpers: crate::jvm_functional_helpers::FunctionalFactoryCatalog,
    source_members: crate::jvm_source_members::SourceMemberCatalog,
}
impl MetadataCensus {
    pub(crate) fn functional_helpers(&self)->&crate::jvm_functional_helpers::FunctionalFactoryCatalog {
        &self.functional_helpers
    }
    pub(crate) fn from_expected_closure(
        closure: &ExpectedDefinitionClosure,
    ) -> Result<Self, Frontier> {
        closure.plan().validate_unchanged()?;
        let mut classes = vec![];
        fn originated_owner<'a>(types: &'a [TypeDecl], original: &OriginalDeclarationId, out: &mut Vec<&'a TypeDecl>) {
            for owner in types {
                if owner_id(owner).is_ok_and(|id| id == original) { out.push(owner); }
                for member in &owner.members { if let Member::Type(child) = member {
                    originated_owner(std::slice::from_ref(child), original, out);
                }}
            }
        }
        fn visit(
            types: &[TypeDecl],
            value_origin_types: &[TypeDecl],
            closure: &ExpectedDefinitionClosure,
            classes: &mut Vec<SourceClass>,
        ) -> Result<(), Frontier> {
            for owner in types {
                let names = owner.source_names.as_ref().ok_or_else(|| {
                    Frontier::new("jvm_owner_origin", "missing original source names")
                })?;
                let original = names
                    .original_declaration
                    .as_ref()
                    .filter(|id| id.matches_type_declaration(owner))
                    .ok_or_else(|| {
                        Frontier::new("jvm_owner_origin", "missing exact original owner")
                    })?;
                let bytes = closure.class_bytes(&names.binary).ok_or_else(|| {
                    Frontier::new(
                        "jvm_definition_census",
                        "expected Source class bytes absent",
                    )
                })?;
                let header = classfile::parse(bytes)?;
                if header.binary_name() != names.binary {
                    return Err(Frontier::new(
                        "jvm_definition_census",
                        "class binary name disagrees with exact original owner",
                    ));
                }
                let key = ClassKey {
                    descriptor: format!("L{};", names.binary.replace('.', "/")),
                    module: String::new(),
                    source_owner: Some(original.clone()),
                    compiler_helper: None,
                    functional_helper: None,
                    array_literal_lookup: None,
                };
                let mut fields = vec![];
                for member in &owner.members {
                    if let Member::Field(field) = member {
                        let id = field
                            .original_type_use
                            .as_ref()
                            .map(|u| u.declaration())
                            .filter(|id| {
                                id.is_direct_field_of(original)
                                    && id.matches_declaration_span(field.span)
                            })
                            .ok_or_else(|| {
                                Frontier::new("jvm_field_origin", "missing exact original field")
                            })?;
                        let actual = header.field(id.original_name())?;
                        if actual.is_static() != field.modifiers.contains(&Modifier::Static)
                            || actual.is_final() != field.modifiers.contains(&Modifier::Final)
                            || (actual.flags() & 0x0040 != 0) != field.modifiers.contains(&Modifier::Volatile)
                        {
                            return Err(Frontier::new(
                                "jvm_field_flags",
                                "source/header static-final-volatile disagreement",
                            ));
                        }
                        fields.push((
                            field.clone(),
                            FieldKey {
                                owner: key.clone(),
                                name: id.original_name().into(),
                                descriptor: actual.descriptor().into(),
                                is_static: actual.is_static(),
                                is_final: actual.is_final(),
                                is_volatile: actual.flags() & 0x0040 != 0,
                                original: Some(id.clone()),
                                constant: actual.constant().cloned(),
                            },
                        ));
                    }
                }
                if classes
                    .iter()
                    .any(|class| class.key.descriptor == key.descriptor)
                {
                    return Err(Frontier::new(
                        "jvm_definition_census",
                        "duplicate source binary descriptor",
                    ));
                }
                let mut originated = Vec::new();
                originated_owner(value_origin_types, original, &mut originated);
                let [with_origins] = originated.as_slice() else {
                    return Err(Frontier::new("jvm_original_parse", "raw parser policies disagree on original declaration census"));
                };
                classes.push(SourceClass {
                    original_owner: owner.clone(),
                    original_owner_with_value_origins: (*with_origins).clone(),
                    key,
                    header,
                    fields,
                });
                for member in &owner.members {
                    if let Member::Type(child) = member {
                        visit(std::slice::from_ref(child), value_origin_types, closure, classes)?;
                    }
                }
            }
            Ok(())
        }
        for unit in closure.plan().original_units() {
            let parsed = crate::parser::parse_java_source(unit.source());
            if parsed.diagnostics.has_errors() {
                return Err(Frontier::new(
                    "jvm_original_parse",
                    "expected unit no longer parses",
                ));
            }
            let with_origins = crate::parser::parse_java_source_for_jvm(unit.source());
            if with_origins.diagnostics.has_errors() {
                return Err(Frontier::new("jvm_original_parse", "expected JVM origin unit no longer parses"));
            }
            visit(&parsed.program.types, &with_origins.program.types, closure, &mut classes)?;
        }
        classes.sort_by_key(|class| class.key.sort_key());
        Ok(Self {
            classes,
            original_units: closure.plan().original_units().to_vec(),
            helpers: closure.cast_helpers().clone(),
            functional_helpers: closure.functional_helpers().clone(),
            source_members: closure.source_members().clone(),
        })
    }
    pub(crate) fn source_classes(&self) -> impl Iterator<Item = (&ClassKey, &ClassHeader)> {
        self.classes.iter().map(|class| (&class.key, &class.header))
    }
    fn source(&self, owner: &OriginalDeclarationId) -> Option<&SourceClass> {
        let mut rows = self
            .classes
            .iter()
            .filter(|class| class.key.source_owner.as_ref() == Some(owner));
        let row = rows.next()?;
        rows.next().is_none().then_some(row)
    }
    pub(crate) fn field(&self, owner: &TypeDecl, field: &FieldDecl) -> Result<FieldKey, Frontier> {
        let origin = owner_id(owner)?;
        let class = self.source(origin).ok_or_else(|| {
            Frontier::new(
                "jvm_definition_census",
                "owner absent from expected definitions",
            )
        })?;
        let id = field
            .original_type_use
            .as_ref()
            .map(|u| u.declaration())
            .filter(|id| id.is_direct_field_of(origin) && id.matches_declaration_span(field.span))
            .ok_or_else(|| {
                Frontier::new("jvm_field_origin", "current field has wrong lexical origin")
            })?;
        let mut rows = class.fields.iter().filter(|(_, key)| key.original.as_ref() == Some(id));
        let (raw, key) = rows.next().ok_or_else(|| {
            Frontier::new(
                "jvm_field_origin",
                "original field absent from expected census",
            )
        })?;
        if rows.next().is_some() || raw.name != field.name {
            return Err(Frontier::new(
                "jvm_field_origin",
                "ambiguous/current field name disagreement",
            ));
        }
        if crate::parser::expression_identifier_name(id.original_name()) != field.name
            || key.is_static != field.modifiers.contains(&Modifier::Static)
            || key.is_final != field.modifiers.contains(&Modifier::Final)
            || key.is_volatile != field.modifiers.contains(&Modifier::Volatile)
        {
            return Err(Frontier::new(
                "jvm_field_origin",
                "current field flags/name changed",
            ));
        }
        if !compatible_java(&key.value_type()?, &field.ty) {
            return Err(Frontier::new(
                "jvm_field_type",
                "current field lost its original reference/primitive family",
            ));
        }
        Ok(key.clone())
    }
    fn selected_class(
        &self,
        selected: VerifiedExecutableSelection<'_>,
    ) -> Result<ClassKey, Frontier> {
        if let Some(original) = selected.target_source_owner() {
            if !selected.target_module().is_empty() {
                return Err(Frontier::new(
                    "jvm_source_module",
                    "named-module SOURCE definition is not supplied by this isolated loader closure",
                ));
            }
            let class = self.source(original).ok_or_else(|| {
                Frontier::new(
                    "jvm_source_target",
                    "selected source owner has no expected class",
                )
            })?;
            if class.key.binary_name().as_deref() != Some(selected.target_binary_owner()) {
                return Err(Frontier::new(
                    "jvm_source_target",
                    "original selected binary/source owner mismatch",
                ));
            }
            Ok(class.key.clone())
        } else if selected.target_origin() == "CLASS" {
            Ok(ClassKey::platform(
                selected.target_binary_owner(),
                selected.target_module(),
            ))
        } else {
            Err(Frontier::new(
                "jvm_source_target",
                "unpositioned source owner is not executable",
            ))
        }
    }
    fn validate_callable_family(
        &self,
        owner: &TypeDecl,
        fragment: BodyFragment<'_>,
    ) -> Result<(), Frontier> {
        let class = self
            .source(owner_id(owner)?)
            .ok_or_else(|| Frontier::new("jvm_callable_type", "original owner absent"))?;
        let params = |raw: &[Param], current: &[Param]| {
            raw.len() == current.len()
                && raw.iter().zip(current).all(|(raw, current)| {
                    raw.name == current.name
                        && raw.is_varargs == current.is_varargs
                        && same_java_family(&raw.ty, &current.ty)
                })
        };
        match fragment {
            BodyFragment::Method(current) => {
                let mut originals =
                    class
                        .original_owner
                        .members
                        .iter()
                        .filter_map(|member| match member {
                            Member::Method(method) if method.span == current.span => Some(method),
                            _ => None,
                        });
                let raw = originals.next().ok_or_else(|| {
                    Frontier::new(
                        "jvm_callable_type",
                        "method absent from exact original owner",
                    )
                })?;
                if originals.next().is_some()
                    || raw.name != current.name
                    || !params(&raw.params, &current.params)
                    || !same_java_family(&raw.return_type, &current.return_type)
                    || raw.modifiers.contains(&Modifier::Static)
                        != current.modifiers.contains(&Modifier::Static)
                {
                    return Err(Frontier::new(
                        "jvm_callable_type",
                        "current callable changed original primitive/reference family",
                    ));
                }
            }
            BodyFragment::ConstructorArgument { constructor: current, .. }
            | BodyFragment::ConstructorStatements {
                constructor: current,
                ..
            }
            | BodyFragment::ConstructorFinalRhs {
                constructor: current,
                ..
            } => {
                let mut originals =
                    class
                        .original_owner
                        .members
                        .iter()
                        .filter_map(|member| match member {
                            Member::Constructor(ctor) if ctor.span == current.span => Some(ctor),
                            _ => None,
                        });
                let raw = originals.next().ok_or_else(|| {
                    Frontier::new(
                        "jvm_callable_type",
                        "constructor absent from exact original owner",
                    )
                })?;
                if originals.next().is_some() || !params(&raw.params, &current.params) {
                    return Err(Frontier::new(
                        "jvm_callable_type",
                        "current constructor changed original primitive/reference family",
                    ));
                }
            }
            _ => {}
        }
        Ok(())
    }
    /// The field header supplies its physical descriptor; only an independent
    /// original declaration TYPE graph can identify a new platform component.
    fn declared_field_component(&self, input:&BodyInput<'_>, current:&FieldDecl, field:&FieldKey) -> Result<ClassKey,Frontier> {
        use crate::original_java_authority::{OriginalJavaTypeSelection as T,OriginalSelectedTypeOrigin as O};
        if input.provenance.is_none() {
            // Preserve the existing exact-raw SOURCE-only tier; it cannot mint
            // a JDK component from a descriptor or a guessed Java spelling.
            return self.component_class(field.descriptor.strip_prefix('[').ok_or_else(||Frontier::new("jvm_array_component","field is not an array"))?);
        }
        let queries=input.queries.ok_or_else(||Frontier::new("jvm_array_component","prepared field component needs guarded original TYPE queries"))?;
        let source=self.source(owner_id(input.owner)?).ok_or_else(||Frontier::new("jvm_array_component","array field owner is outside expected definitions"))?;
        let id=current.original_type_use.as_ref().map(|origin|origin.declaration()).ok_or_else(||Frontier::new("jvm_array_component","array field lost its declaration TYPE identity"))?;
        let mut raw=source.fields.iter().filter(|(_,key)|key.original.as_ref()==Some(id));
        let (original,expected)=raw.next().ok_or_else(||Frontier::new("jvm_array_component","original array field is absent"))?;
        if raw.next().is_some() || expected!=field {
            return Err(Frontier::new("jvm_array_component","array field header/origin disagrees"));
        }
        let selected=queries.declared_field_type(input.unit,original)?.ok_or_else(||Frontier::new("jvm_array_component","array field lacks genuine original declaration TYPE"))?;
        if original.original_type_use.as_ref()!=Some(selected.original())
            || selected.declared_type()!=&original.ty
            || declared_array_field_descriptor(selected.selected()).as_deref()!=Some(field.descriptor.as_str()) {
            return Err(Frontier::new("jvm_array_component","array field TYPE graph differs from exact classfile descriptor"));
        }
        let T::Array(component)=selected.selected() else{return Err(Frontier::new("jvm_array_component","declared field TYPE is not an array"));};
        let class=match component.as_ref() {
            T::Declared{binary_name,module,origin:O::Class,..} if !binary_name.is_empty() && !module.is_empty()=>ClassKey::platform(binary_name,module),
            T::Declared{binary_name,module,origin:O::Source,..} if module.is_empty()=>{
                let mut candidates=self.classes.iter().filter(|source|
                    source.original_owner.source_names.as_ref().is_some_and(|names|
                        &names.binary==binary_name && names.original_declaration.as_ref()==source.key.source_owner.as_ref()));
                let source=candidates.next().ok_or_else(||Frontier::new("jvm_array_component","selected Source component has no original definition"))?;
                if candidates.next().is_some(){return Err(Frontier::new("jvm_array_component","ambiguous original Source array component"));}
                self.source(source.key.source_owner.as_ref().ok_or_else(||Frontier::new("jvm_array_component","Source component declaration is absent"))?).ok_or_else(||Frontier::new("jvm_array_component","Source component declaration cannot join expected census"))?.key.clone()
            },
            _=>return Err(Frontier::new("jvm_array_component","implicit array component needs a single originally selected declared class; nested/type-variable components remain unsupported")),
        };
        if field.descriptor.strip_prefix('[')!=Some(class.descriptor()) {
            return Err(Frontier::new("jvm_array_component","selected component and field descriptor disagree"));
        }
        Ok(class)
    }
    fn component_class(&self, descriptor: &str) -> Result<ClassKey, Frontier> {
        let mut rows = self
            .classes
            .iter()
            .filter(|class| class.key.descriptor == descriptor);
        if let Some(class) = rows.next() {
            if rows.next().is_some() {
                return Err(Frontier::new(
                    "jvm_array_component",
                    "ambiguous source component",
                ));
            }
            return Ok(class.key.clone());
        }
        Err(Frontier::new(
            "jvm_array_component",
            "reference array component needs an exact original TYPE/selected member Class receipt",
        ))
    }
}
fn declared_array_field_descriptor(graph:&crate::original_java_authority::OriginalJavaTypeSelection)->Option<String> {
    use crate::original_java_authority::OriginalJavaTypeSelection as T;
    match graph {
        T::Array(inner)=>Some(format!("[{}",declared_array_field_descriptor(inner)?)),
        T::Declared{binary_name,..}=>Some(format!("L{};",binary_name.replace('.',"/"))),
        _=>None,
    }
}
fn owner_id(owner: &TypeDecl) -> Result<&OriginalDeclarationId, Frontier> {
    owner
        .source_names
        .as_ref()
        .and_then(|names| names.original_declaration.as_ref())
        .filter(|id| id.matches_type_declaration(owner))
        .ok_or_else(|| Frontier::new("jvm_owner_origin", "missing exact original named owner"))
}
fn same_java_family(raw: &JavaType, current: &JavaType) -> bool {
    match raw {
        JavaType::Void => matches!(current, JavaType::Void),
        JavaType::Primitive(primitive) => *current == JavaType::Primitive(*primitive),
        _ => crate::execution_world::is_java_reference(current),
    }
}
fn compatible_java(value: &ValueType, java: &JavaType) -> bool {
    match value {
        ValueType::Void => *java == JavaType::Void,
        ValueType::Primitive(primitive) => *java == JavaType::Primitive(*primitive),
        ValueType::Reference(_) => !matches!(
            crate::types::without_nullable(java),
            JavaType::Void | JavaType::Primitive(_)
        ),
    }
}

/// Immutable body provenance, built ONCE at the actual prepared-program cut.
/// TYPE snapshots alone are not execution grants: independently replay the
/// existing raw->prepared recipe first, then exact existing resolver/capture
/// output. Consumers cannot mint this from an arbitrary current body snapshot.
#[derive(Debug)]
pub(crate) struct CurrentBodyProvenance {
    expected: Program,
    environment: VerifiedOriginalEnvironment,
    world: WorldPlan,
    source_frames: Vec<(PathBuf, String)>,
}
fn source_frames(census: &MetadataCensus) -> Vec<(PathBuf, String)> {
    census
        .original_units
        .iter()
        .map(|unit| (unit.path().to_owned(), unit.raw_sha256()))
        .collect()
}
fn replay_primary_preparation(
    census: &MetadataCensus,
    environment: &VerifiedOriginalEnvironment,
    world: &WorldPlan,
    prepared: &crate::original_string_type_binding::PreparedOriginalTypeReplay,
) -> Result<crate::original_string_type_binding::PreparedOriginalTypeReplay, Frontier> {
    use crate::original_java_authority::OriginalTypeUnitRole as Role;
    use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};
    if !world.is_jvm() || census.original_units.is_empty() {
        return Err(Frontier::new(
            "jvm_body_preparation",
            "prepared body needs the complete upfront primary SOURCE census",
        ));
    }
    environment.validate_unchanged()?;
    let hashes = census
        .original_units
        .iter()
        .map(|unit| format!("{:x}", Sha256::digest(unit.source().as_bytes())))
        .collect::<Vec<_>>();
    if hashes != world.raw_source_sha256() {
        return Err(Frontier::new(
            "jvm_body_preparation",
            "prepared body SOURCE order/content differs from upfront JVM world",
        ));
    }
    let policies = prepared.raw_value_origin_policies();
    if policies.len() != census.original_units.len()
        || policies.iter().zip(&census.original_units).any(|((source, _), unit)| source != unit.source()) {
        return Err(Frontier::new("jvm_body_preparation", "raw parser policy census differs from original SOURCE order/content"));
    }
    let mut parsed = census.original_units.iter().zip(policies).map(|(unit, (_, enabled))| {
        if *enabled { crate::parser::parse_java_source_for_jvm(unit.source()) }
        else { crate::parser::parse_java_source(unit.source()) }
    }).collect::<Vec<_>>();
    if parsed.iter().any(|unit| unit.diagnostics.has_errors()) {
        return Err(Frontier::new(
            "jvm_body_preparation",
            "original body census no longer parses",
        ));
    }
    let owned = std::sync::Arc::new(environment.clone());
    let context = owned.type_selection_context(
        &census
            .original_units
            .iter()
            .zip(&parsed)
            .map(|(source, unit)| (source.path().to_owned(), Role::Primary, unit))
            .collect::<Vec<_>>(),
    )?;
    let identities = census
        .original_units
        .iter()
        .map(|unit| (Some(unit.path()), Role::Primary))
        .collect::<Vec<_>>();
    let receipt = {
        let mut units = parsed
            .iter_mut()
            .zip(&census.original_units)
            .map(|(unit, source)| (&mut unit.program, source.source()))
            .collect::<Vec<_>>();
        let receipt=crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut units,Some(OriginalTypeContextBinding{context:&context,units:&identities}))
            .map_err(|pending|Frontier::new("jvm_body_preparation",pending.join("\n")))?;
        if !receipt.matches_current_bound_units(
            &units
                .iter()
                .map(|(program, source)| (&**program, *source))
                .collect::<Vec<_>>(),
        ) {
            return Err(Frontier::new(
                "jvm_body_preparation",
                "raw body changed before controlled preparation",
            ));
        }
        receipt
    };
    let scopes = crate::scoped_type_parameters::original_scopes_for_programs(
        &parsed.iter().map(|unit| &unit.program).collect::<Vec<_>>(),
    );
    let mut names = BTreeSet::new();
    scopes
        .as_ref()
        .map_err(|reason| Frontier::new("jvm_body_preparation", reason.clone()))?
        .reserve_identifiers(&mut names);
    for (unit, source) in parsed.iter_mut().zip(&census.original_units) {
        let pending = crate::prepare_program_after_parse_with_scopes(
            &mut unit.program,
            source.source(),
            &scopes,
            &mut names,
        );
        if !pending.is_empty() {
            return Err(Frontier::new("jvm_body_preparation", pending.join("\n")));
        }
    }
    {
        let mut units = parsed
            .iter_mut()
            .map(|unit| &mut unit.program)
            .collect::<Vec<_>>();
        crate::qualify_duplicate_program_type_names(&mut units);
        let binders = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
        for unit in &mut units {
            let pending = binders.normalize(unit);
            if !pending.is_empty() {
                return Err(Frontier::new("jvm_body_preparation", pending.join("\n")));
            }
        }
        world.normalize_units(&mut units);
    }
    let mut namespace = Program::default();
    for unit in &parsed {
        crate::merge_program_context(&mut namespace, unit.program.clone());
    }
    receipt
        .seal_prepared(
            &namespace,
            &parsed.iter().map(|unit| &unit.program).collect::<Vec<_>>(),
            PreparedNamespaceMerge::Empty,
        )
        .map_err(Into::into)
}
fn replay_resolved_body(
    prepared: &crate::original_string_type_binding::PreparedOriginalTypeReplay,
    facts: &crate::facts::FactSet,
) -> Result<Program, Frontier> {
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(
        prepared.namespace(),
        std::sync::Arc::clone(prepared),
    )?;
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        prepared.namespace(),
        crate::diagnostics::DiagnosticBag::new(),
        &symbols,
        facts,
    );
    if resolved.diagnostics.has_errors() {
        return Err(Frontier::new(
            "jvm_body_preparation",
            format!(
                "canonical prepared resolution failed: {:?}",
                resolved.diagnostics
            ),
        ));
    }
    Ok(crate::program_with_synthetic_local_capture_types(
        resolved.program,
        &resolved.facts,
    ))
}
impl CurrentBodyProvenance {
    pub(crate) fn for_prepared_program(
        program: &Program,
        environment: &VerifiedOriginalEnvironment,
        world: &WorldPlan,
        census: &MetadataCensus,
        prepared: &crate::original_string_type_binding::PreparedOriginalTypeReplay,
        facts: &crate::facts::FactSet,
    ) -> Result<Self, Frontier> {
        let replay = replay_primary_preparation(census, environment, world, prepared)?;
        if replay.namespace() != prepared.namespace() || replay.units() != prepared.units() {
            return Err(Frontier::new(
                "jvm_body_preparation",
                "published TYPE catalog differs from independently controlled original preparation",
            ));
        }
        let expected = replay_resolved_body(prepared, facts)?;
        if &expected != program {
            return Err(Frontier::new(
                "jvm_body_provenance",
                "current algorithm differs from canonical original prepared/resolved program",
            ));
        }
        environment.validate_unchanged()?;
        Ok(Self {
            expected,
            environment: environment.clone(),
            world: world.clone(),
            source_frames: source_frames(census),
        })
    }
    fn validate(&self, input: &BodyInput<'_>) -> Result<(), Frontier> {
        if &self.environment != input.environment
            || &self.world != input.world
            || self.source_frames != source_frames(input.census)
            || &self.expected != input.program
        {
            return Err(Frontier::new(
                "jvm_body_provenance",
                "body certificate belongs to another universe/world or changed current program",
            ));
        }
        Ok(())
    }
}
fn validate_body_provenance<'a>(input: &BodyInput<'a>) -> Result<Option<&'a TypeDecl>, Frontier> {
    if let Some(provenance) = input.provenance {
        provenance.validate(input)?;
        return Ok(None);
    }
    // Without the canonical prepared certificate this tier admits exact raw
    // parser bodies only, including their already-normalized Java names.
    let original = input
        .census
        .source(owner_id(input.owner)?)
        .ok_or_else(|| Frontier::new("jvm_body_provenance", "original raw owner absent"))?;
    if input.owner == &original.original_owner { return Ok(Some(&original.original_owner)); }
    if input.owner == &original.original_owner_with_value_origins {
        return Ok(Some(&original.original_owner_with_value_origins));
    }
    Err(Frontier::new(
        "jvm_body_provenance",
        "changed/prepared body needs a canonical prepared-program certificate",
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReceiverFrame {
    Instance,
    Static,
    PreThis,
}
impl ReceiverFrame {
    pub(crate) fn requires_receiver(self) -> bool { self == Self::Instance }
}
/// Lowering frame metadata, never a fabricated JavaIR declaration.
#[derive(Debug, Clone)]
pub(crate) struct BodyParameterView {
    pub(crate) name: String,
    pub(crate) source_name: String,
    pub(crate) binding: Option<crate::binding_id::BindingId>,
    pub(crate) ty: JavaType,
}
impl From<&Param> for BodyParameterView {
    fn from(param: &Param)->Self { Self {name:param.name.clone(),source_name:param.source_name.clone(),
        binding:param.binding.clone(),ty:param.ty.clone()} }
}
#[derive(Debug, Clone, Copy)]
pub(crate) enum BodyFragment<'a> {
    LambdaBody { lambda: &'a Expr },
    Method(&'a MethodDecl),
    ConstructorArgument {
        constructor: &'a ConstructorDecl,
        chain_kind: ConstructorInvocationKind,
        argument_index: usize,
        value: &'a Expr,
    },
    ConstructorStatements {
        constructor: &'a ConstructorDecl,
        action_index: usize,
        statements: &'a [Stmt],
    },
    ConstructorFinalRhs {
        constructor: &'a ConstructorDecl,
        action_index: usize,
        field: &'a FieldDecl,
        value: &'a Expr,
    },
    FieldRhs {
        field: &'a FieldDecl,
        value: &'a Expr,
    },
    InitializerStatements {
        initializer: &'a InstanceInitializerDecl,
        action_index: usize,
        statements: &'a [Stmt],
    },
    InitializerFinalRhs {
        initializer: &'a InstanceInitializerDecl,
        action_index: usize,
        field: &'a FieldDecl,
        value: &'a Expr,
    },
    StaticBlock {
        block: &'a StaticInitBlock,
        ordinal: usize,
    },
}
pub(crate) struct BodyInput<'a> {
    pub(crate) unit: &'a Path,
    pub(crate) environment: &'a VerifiedOriginalEnvironment,
    /// Available only inside the structured, bookended callback frame.
    /// Standalone callers retain the ordinary per-query freshness checks.
    pub(crate) queries: Option<&'a crate::original_java_authority::PlanningQueries<'a>>,
    pub(crate) program: &'a Program,
    pub(crate) owner: &'a TypeDecl,
    pub(crate) fragment: BodyFragment<'a>,
    pub(crate) context: &'a OriginalExecutableContext,
    pub(crate) world: &'a WorldPlan,
    pub(crate) census: &'a MetadataCensus,
    /// Built once from the actual published preparation, never per body.
    /// None is the explicit exact-raw-only tier.
    pub(crate) provenance: Option<&'a CurrentBodyProvenance>,
}
#[derive(Debug, Clone)]
pub(crate) struct CallPlan {
    member: MemberKey,
    receiver_role: ReceiverRole,
    parameters: Vec<ValueType>,
    result: ValueType,
    raw_result: ValueType,
    reference_helpers: Vec<MemberKey>,
    completed_string: bool,
    conversions: Vec<CallArgumentConversion>,
    expanded: Option<ExpandedArguments>,
}
#[derive(Debug, Clone)]
pub(crate) struct CallArgumentConversion {
    kind: ArgumentConversionKind,
    source: Option<ValueType>,
    target: ValueType,
    bridge: Option<MemberKey>,
}
impl CallArgumentConversion {
    pub(crate) fn kind(&self) -> ArgumentConversionKind {
        self.kind
    }
    pub(crate) fn source(&self) -> Option<&ValueType> {
        self.source.as_ref()
    }
    pub(crate) fn target(&self) -> &ValueType {
        &self.target
    }
    pub(crate) fn bridge(&self) -> Option<&MemberKey> {
        self.bridge.as_ref()
    }
}
#[derive(Debug, Clone)]
pub(crate) struct ExpandedArguments {
    fixed: usize,
    element: ValueType,
    component: Option<ClassKey>,
}
impl ExpandedArguments {
    pub(crate) fn fixed(&self) -> usize {
        self.fixed
    }
    pub(crate) fn element(&self) -> &ValueType {
        &self.element
    }
    pub(crate) fn component(&self) -> Option<&ClassKey> {
        self.component.as_ref()
    }
}
/// Evaluation schedule borrows the actual AST operands; no copied expression
/// grammar is admitted here. Conversion/store completion precedes the next step.
#[derive(Debug)]
pub(crate) enum InvocationArgumentStep<'a> {
    Allocate {
        length: usize,
        recipe: &'a ExpandedArguments,
    },
    Operand {
        expression: &'a Expr,
        conversion: &'a CallArgumentConversion,
        tail: Option<usize>,
    },
}
impl CallPlan {
    pub(crate) fn member(&self) -> &MemberKey {
        &self.member
    }
    pub(crate) fn receiver_role(&self) -> ReceiverRole {
        self.receiver_role
    }
    pub(crate) fn parameters(&self) -> &[ValueType] {
        &self.parameters
    }
    pub(crate) fn result(&self) -> &ValueType {
        &self.result
    }
    pub(crate) fn raw_result(&self) -> &ValueType {
        &self.raw_result
    }
    pub(crate) fn reference_helpers(&self) -> &[MemberKey] {
        &self.reference_helpers
    }
    pub(crate) fn conversions(&self) -> &[CallArgumentConversion] {
        &self.conversions
    }
    pub(crate) fn expanded(&self) -> Option<&ExpandedArguments> {
        self.expanded.as_ref()
    }
    pub(crate) fn argument_steps<'a>(
        &'a self,
        args: &'a [Expr],
    ) -> Result<Vec<InvocationArgumentStep<'a>>, Frontier> {
        if args.len() != self.conversions.len() {
            return Err(Frontier::new(
                "jvm_argument_shape",
                "current operands differ from selected conversion recipe",
            ));
        }
        let fixed = self
            .expanded
            .as_ref()
            .map_or(args.len(), |expanded| expanded.fixed);
        let mut steps = Vec::new();
        for (index, (expression, conversion)) in args.iter().zip(&self.conversions).enumerate() {
            if index == fixed {
                if let Some(recipe) = &self.expanded {
                    steps.push(InvocationArgumentStep::Allocate {
                        length: args.len() - fixed,
                        recipe,
                    });
                }
            }
            steps.push(InvocationArgumentStep::Operand {
                expression,
                conversion,
                tail: self
                    .expanded
                    .as_ref()
                    .filter(|_| index >= fixed)
                    .map(|_| index - fixed),
            });
        }
        if fixed == args.len() {
            if let Some(recipe) = &self.expanded {
                steps.push(InvocationArgumentStep::Allocate { length: 0, recipe });
            }
        }
        Ok(steps)
    }
}
#[derive(Debug, Clone)]
pub(crate) enum Operation {
    Name,
    FunctionalCreate { factory: MemberKey, site: crate::original_java_authority::OriginalFunctionalSiteId, body_operation: u32, target_type: JavaType },
    /// Authenticated Java language adaptation; Source targets still require a
    /// complete original Rust method body in the same callback closure.
    ReferenceCreate { factory: MemberKey, target_type: JavaType },
    This,
    Null,
    StringLiteral(Vec<u16>),
    StringConcat(StringConcatPlan),
    Field(FieldKey),
    SelectedField(FieldPlan),
    /// A subtree proved to be a TYPE/package qualifier of an exact selected
    /// field. It has no standalone value interpretation or Native fallback.
    NamespaceQualifier,
    SpecialReceiver,
    ClassLiteral(ClassKey),
    Call(CallPlan),
    New(CallPlan),
    ArrayRead,
    ArrayLength,
    ArrayInitializer {
        element: ValueType,
        component: Option<ClassKey>,
    },
    ReferenceIdentity,
    PrimitiveCast,
    ReferenceCast { helper: Option<MemberKey> },
    InstanceOf { helper: MemberKey },
    Conditional(ScalarConditionalPlan),
    ReferenceConditional(ConditionalPlan),
}
/// Borrowed creation entry from a current body, not a new execution receipt.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FunctionalCreationView<'plan,'body> {
    expression: &'body Expr,
    site: &'plan crate::original_java_authority::OriginalFunctionalSiteId,
    factory: &'plan MemberKey,
    body_operation: u32,
}
impl<'plan,'body> FunctionalCreationView<'plan,'body> {
    pub(crate) fn expression(&self)->&'body Expr {self.expression}
    pub(crate) fn site(&self)->&'plan crate::original_java_authority::OriginalFunctionalSiteId {self.site}
    pub(crate) fn factory(&self)->&'plan MemberKey {self.factory}
    pub(crate) fn body_operation(&self)->u32 {self.body_operation}
}
#[derive(Debug, Clone)]
pub(crate) enum Route {
    Planned(Operation),
    DelegatePrimitive,
    Unsupported(Frontier),
}
#[derive(Debug)]
struct ExpressionPlan<'a> {
    expression: &'a Expr,
    snapshot: Expr,
    route: Route,
}
fn namespace_field_role(role: crate::original_java_authority::FieldReceiverRole) -> bool {
    matches!(role, crate::original_java_authority::FieldReceiverRole::Type | crate::original_java_authority::FieldReceiverRole::Package)
}
fn mark_namespace_subtree(entries: &mut [ExpressionPlan<'_>], receiver: &Expr) {
    let mut nodes = Vec::new();
    collect_expression(receiver, &mut nodes);
    let pointers = nodes.iter().map(|node| *node as *const Expr as usize).collect::<BTreeSet<_>>();
    for entry in entries {
        if pointers.contains(&(entry.expression as *const Expr as usize)) {
            entry.route = Route::Planned(Operation::NamespaceQualifier);
        }
    }
}
fn classify_field_namespaces(entries: &mut [ExpressionPlan<'_>]) {
    // A selected FIELD receipt plus its exact prepared qualifier contract
    // establishes a namespace root. VALUE/effectful qualifiers grant no waiver.
    let roots = entries.iter().filter_map(|entry| {
        let Route::Planned(Operation::SelectedField(field)) = &entry.route else { return None; };
        if !field.namespace_receiver() { return None; }
        let Expr::FieldAccess(receiver, _, _) = entry.expression else { return None; };
        Some(receiver.as_ref())
    }).collect::<Vec<_>>();
    for root in roots { mark_namespace_subtree(entries, root); }
}

fn classify_special_receivers(entries: &mut [ExpressionPlan<'_>]) {
    // A proved special call consumes the actual header itself. Its exact plain
    // `super` child is a receiver qualifier, never a standalone Java value.
    let roots = entries.iter().filter_map(|entry| {
        let Route::Planned(Operation::Call(call)) = &entry.route else { return None; };
        if call.receiver_role != ReceiverRole::Super || call.member.mode != InvocationMode::Special { return None; }
        let Expr::Call { receiver: Some(receiver), .. } = entry.expression else { return None; };
        matches!(receiver.as_ref(), Expr::Super).then_some(receiver.as_ref())
    }).collect::<Vec<_>>();
    for entry in entries {
        if roots.iter().any(|root| std::ptr::eq(*root, entry.expression)) {
            entry.route = Route::Planned(Operation::SpecialReceiver);
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum AlgorithmProvenance<'a> {
    Raw(&'a TypeDecl),
    Prepared(&'a CurrentBodyProvenance),
}
#[derive(Debug)]
pub(crate) struct BodyPlan<'a> {
    unit: PathBuf,
    owner: &'a TypeDecl,
    owner_snapshot: TypeDecl,
    program: &'a Program,
    provenance: AlgorithmProvenance<'a>,
    fragment: BodyFragment<'a>,
    context: OriginalExecutableContext,
    result: JavaType,
    expressions: Vec<ExpressionPlan<'a>>,
    iterations: Vec<IterationPlan<'a>>,
    catches: Vec<CatchPlan<'a>>,
    boolean_demands: Vec<BooleanDemandPlan<'a>>,
    constructor_argument: Option<constructor_argument_ops::ConstructorArgumentPlan>,
    lambda_body: Option<functional_body_ops::LambdaBodyScope>,
    parameters: Vec<BodyParameterView>,
    fields: Vec<(String, String, FieldKey)>,
    receiver_name: String,
    context_name: String,
    frontiers: Vec<Frontier>,
}
impl<'a> BodyPlan<'a> {
    pub(crate) fn build(input: BodyInput<'a>) -> Result<Self, Frontier> {
        if !input.world.is_jvm() {
            return Err(Frontier::new(
                "jvm_world",
                "operation plan requires upfront JVM world",
            ));
        }
        if let Some(queries) = input.queries {
            queries.validate_environment(input.environment)?;
        } else {
            input.environment.validate_unchanged()?;
        }
        let source_hash = format!(
            "{:x}",
            Sha256::digest(input.context.original_source().as_bytes())
        );
        if !input.world.raw_source_sha256().contains(&source_hash) {
            return Err(Frontier::new(
                "jvm_world_source",
                "context was not in upfront raw JVM-world census",
            ));
        }
        let original = owner_id(input.owner)?;
        if input.census.source(original).is_none() {
            return Err(Frontier::new(
                "jvm_owner_origin",
                "current source owner has no expected byte census",
            ));
        }
        let parsed = if let Some(queries) = input.queries {
            queries.raw_unit(input.unit)?
        } else {
            std::sync::Arc::new(crate::parser::parse_java_source(input.context.original_source()))
        };
        if parsed.diagnostics.has_errors() {
            return Err(Frontier::new(
                "jvm_original_parse",
                "executable context original source does not parse",
            ));
        }
        if let Some(queries) = input.queries {
            queries.bind_index(input.unit, &parsed.original_syntax)?;
        } else {
            input.environment.bind_index(input.unit, &parsed.original_syntax)?;
        }
        if !parsed
            .original_syntax
            .executable_contexts()
            .contains(input.context)
        {
            return Err(Frontier::new(
                "jvm_context_origin",
                "context absent from exact original syntax",
            ));
        }
        let raw_original = validate_body_provenance(&input)?;
        let provenance = match input.provenance {
            Some(proof) => AlgorithmProvenance::Prepared(proof),
            None => AlgorithmProvenance::Raw(raw_original.ok_or_else(|| Frontier::new("jvm_body_provenance", "exact raw parser image absent"))?),
        };
        let constructor_argument = constructor_argument_ops::plan(&input)?;
        let lambda_body = functional_body_ops::plan(&input)?;
        let (result, roots) = validate_fragment(input.owner, input.fragment, input.context, constructor_argument.as_ref(), lambda_body.as_ref())?;
        let parameters = if let Some(scope)=&lambda_body {scope.parameters().to_vec()} else {
            let declared:&[Param]=match input.fragment {
                BodyFragment::Method(method)=>&method.params,
                BodyFragment::ConstructorArgument {constructor,..}
                |BodyFragment::ConstructorStatements {constructor,..}
                |BodyFragment::ConstructorFinalRhs {constructor,..}=>&constructor.params,
                _=>&[],
            };
            declared.iter().map(BodyParameterView::from).collect()
        };
        input
            .census
            .validate_callable_family(input.owner, input.fragment)?;

        if !current_owner_in_program(input.program, input.owner) {
            return Err(Frontier::new(
                "jvm_owner_scope",
                "current owner not exact program declaration",
            ));
        }
        let mut expressions = vec![];
        for root in roots {
            collect_expression(root, &mut expressions);
        }
        let mut seen = BTreeSet::new();
        expressions.retain(|expr| seen.insert(*expr as *const Expr as usize));
        let mut fields = vec![];
        for member in &input.owner.members {
            if let Member::Field(field) = member {
                let key = input.census.field(input.owner, field)?;
                fields.push((field.name.clone(), key.name.clone(), key));
            }
        }
        let mut identifiers = BTreeSet::new();
        // Reserve declaration names too, including unused locals/parameters.
        // A callback context/receiver must not be shadowed by original Java.
        for member in &input.owner.members {
            match member {
                Member::Method(method) => {
                    for param in &method.params {
                        identifiers.insert(param.name.clone());
                    }
                }
                Member::Constructor(ctor) => {
                    for param in &ctor.params {
                        identifiers.insert(param.name.clone());
                    }
                }
                _ => {}
            }
        }
        fn local_names(statements: &[Stmt], out: &mut BTreeSet<String>) {
            for statement in statements {
                match statement {
                    Stmt::VarDecl { name, .. } => {
                        out.insert(name.clone());
                    }
                    Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
                        local_names(&block.statements, out)
                    }
                    Stmt::If {
                        then_block,
                        else_block,
                        ..
                    } => {
                        local_names(&then_block.statements, out);
                        if let Some(block) = else_block {
                            local_names(&block.statements, out);
                        }
                    }
                    Stmt::While { body, .. }
                    | Stmt::DoWhile { body, .. }
                    | Stmt::EnhancedFor { body, .. } => local_names(&body.statements, out),
                    Stmt::For { init, body, .. } => {
                        local_names(init, out);
                        local_names(&body.statements, out);
                    }
                    Stmt::Try {
                        resources,
                        body,
                        catches,
                        finally_block,
                    } => {
                        local_names(resources, out);
                        local_names(&body.statements, out);
                        for catch in catches {
                            out.insert(catch.name.clone());
                            local_names(&catch.body.statements, out);
                        }
                        if let Some(block) = finally_block {
                            local_names(&block.statements, out);
                        }
                    }
                    Stmt::Switch { cases, .. } => {
                        for case in cases {
                            local_names(&case.statements, out);
                        }
                    }
                    _ => {}
                }
            }
        }
        for member in &input.owner.members {
            match member {
                Member::Method(method) => {
                    if let Some(block) = &method.body {
                        local_names(&block.statements, &mut identifiers);
                    }
                }
                Member::Constructor(ctor) => {
                    if let Some(block) = &ctor.body {
                        local_names(&block.statements, &mut identifiers);
                    }
                }
                _ => {}
            }
        }
        for parameter in &parameters {
            identifiers.insert(parameter.name.clone());
            identifiers.insert(parameter.source_name.clone());
        }
        for expr in &expressions {
            if let Expr::Var(name, _) = expr {
                identifiers.insert(name.clone());
            }
        }
        let fresh = |base: &str| {
            let mut name = base.to_string();
            while identifiers.contains(&name) {
                name.push('_');
            }
            name
        };
        let receiver_name = fresh("__jvm_receiver");
        let context_name = fresh("__jvm_context");
        let mut planned = vec![];
        for expression in expressions {
            let mut route = plan_expression(&input, expression, &fields);
            if constructor_argument.is_some() {
                if let Err(reason) = constructor_argument_ops::check_receiver(&route) { route = Route::Unsupported(reason); }
            }
            planned.push(ExpressionPlan {
                expression,
                snapshot: expression.clone(),
                route,
            });
        }
        classify_field_namespaces(&mut planned);
        reference_create_ops::classify_namespaces(&mut planned);
        classify_special_receivers(&mut planned);
        string_concat_ops::classify(&input, &mut planned)?;
        let mut frontiers: Vec<Frontier> = planned.iter().filter_map(|entry| match &entry.route {
            Route::Unsupported(reason) => Some(reason.clone()), _ => None,
        }).collect();
        let mut iterations=vec![];
        for statement in iteration_ops::collect(input.fragment) {
            match iteration_ops::plan(&input,statement) {
                Ok(Some(plan))=>iterations.push(plan), Ok(None)=>{}, Err(reason)=>frontiers.push(reason),
            }
        }
        let mut catches = Vec::new();
        for statement in catch_ops::collect(input.fragment) {
            match catch_ops::plan(&input, statement) {
                Ok(plan) => catches.push(plan), Err(reason) => frontiers.push(reason),
            }
        }
        if let Some(queries) = input.queries {
            queries.validate_environment(input.environment)?;
        } else {
            input.environment.validate_unchanged()?;
        }
        let mut plan = Self {
            unit: input.unit.to_path_buf(),
            owner: input.owner,
            owner_snapshot: input.owner.clone(),
            program: input.program,
            provenance,
            fragment: input.fragment,
            context: input.context.clone(),
            result,
            expressions: planned,
            iterations,
            catches,
            boolean_demands: Vec::new(),
            constructor_argument,
            lambda_body,
            parameters,
            fields,
            receiver_name,
            context_name,
            frontiers,
        };
        if plan.frontiers.is_empty() { plan.boolean_demands = boolean_ops::build(&plan)?; }
        Ok(plan)
    }
    pub(crate) fn boolean_unbox(&self, expression: &Expr) -> Option<&BooleanDemandPlan<'a>> {
        if !self.matches_current() { return None; }
        self.boolean_demands.iter().find(|demand| demand.is_expression(expression))
    }
    pub(crate) fn owner(&self) -> &'a TypeDecl {
        self.owner
    }
    pub(crate) fn unit(&self) -> &Path {
        &self.unit
    }
    pub(crate) fn fragment(&self) -> BodyFragment<'a> {
        self.fragment
    }
    pub(crate) fn context(&self) -> &OriginalExecutableContext {
        &self.context
    }
    pub(crate) fn result_type(&self) -> &JavaType {
        &self.result
    }
    pub(crate) fn constructor_argument_descriptor(&self) -> Option<&str> {
        self.constructor_argument.as_ref().map(|recipe| recipe.declared_descriptor())
    }
    pub(crate) fn constructor_argument_conversion(&self) -> Option<&CallArgumentConversion> {
        self.constructor_argument.as_ref().map(|recipe| recipe.conversion())
    }
    pub(crate) fn receiver_frame(&self) -> ReceiverFrame {
        match self.fragment {
            BodyFragment::LambdaBody { .. } => ReceiverFrame::Static,
            BodyFragment::ConstructorArgument { .. } => ReceiverFrame::PreThis,
            BodyFragment::Method(method) if method.modifiers.contains(&Modifier::Static) => ReceiverFrame::Static,
            BodyFragment::FieldRhs { field, .. } if field.modifiers.contains(&Modifier::Static) => ReceiverFrame::Static,
            BodyFragment::StaticBlock { .. } => ReceiverFrame::Static,
            _ => ReceiverFrame::Instance,
        }
    }
    pub(crate) fn receiver_name(&self) -> &str {
        &self.receiver_name
    }
    pub(crate) fn context_name(&self) -> &str {
        &self.context_name
    }
    pub(crate) fn frontiers(&self) -> &[Frontier] {
        &self.frontiers
    }
    pub(crate) fn return_shape(
        &self,
        reps: &crate::representation::RepresentationPlan,
    ) -> Option<crate::slot_shape::RustSlotShape> {
        crate::shape_projection::return_shape_for_java_type(reps, &self.result)
    }
    pub(crate) fn matches_current(&self) -> bool {
        (match self.provenance {
            AlgorithmProvenance::Raw(original) => self.owner == original,
            AlgorithmProvenance::Prepared(proof) => self.program == &proof.expected,
        }) && self.owner == &self.owner_snapshot
            && self.lambda_body.as_ref().is_none_or(|scope| matches!(self.fragment,BodyFragment::LambdaBody {lambda} if scope.matches_current(lambda)))
            && self.catches.iter().all(CatchPlan::matches_current)
            && self.iterations.iter().all(IterationPlan::matches_current)
            && self
                .expressions
                .iter()
                .all(|entry| entry.expression == &entry.snapshot)
    }
    pub(crate) fn certified_current_body(&self) -> Result<CertifiedCurrentBody<'_, 'a>, Frontier> {
        if !self.matches_current() {
            return Err(Frontier::new(
                "jvm_body_provenance",
                "current algorithm no longer matches its certified source recipe",
            ));
        }
        if let Some(frontier) = self.frontiers.first() {
            return Err(frontier.clone());
        }
        Ok(CertifiedCurrentBody { body: self })
    }
    pub(crate) fn operation(&self, expr: &Expr) -> Route {
        if !self.matches_current() {
            return Route::Unsupported(Frontier::new(
                "jvm_stale_body",
                "typed current fragment changed",
            ));
        }
        self.expressions
            .iter()
            .find(|entry| std::ptr::eq(entry.expression, expr))
            .map(|entry| entry.route.clone())
            .unwrap_or_else(|| {
                Route::Unsupported(Frontier::new(
                    "jvm_foreign_expression",
                    "expression is outside exact current fragment",
                ))
            })
    }
    pub(crate) fn iteration(&self, statement: &Stmt) -> Result<&IterationPlan<'a>,Frontier> {
        if !self.matches_current() {return Err(Frontier::new("jvm_stale_body","iteration body changed"));}
        self.iterations.iter().find(|plan|plan.is_statement(statement))
            .ok_or_else(||Frontier::new("jvm_foreign_iteration","statement has no exact current iteration plan"))
    }
    pub(crate) fn functional_creations(&self)->Result<Vec<FunctionalCreationView<'_,'a>>,Frontier> {
        if !self.matches_current() {return Err(Frontier::new("jvm_stale_body","functional creation body changed"));}
        if let Some(frontier)=self.frontiers.first() {return Err(frontier.clone());}
        Ok(self.expressions.iter().filter_map(|entry| match &entry.route {
            Route::Planned(Operation::FunctionalCreate {factory,site,body_operation,..})=>Some(FunctionalCreationView {
                expression:entry.expression,site,factory,body_operation:*body_operation,
            }),
            _=>None,
        }).collect())
    }
    pub(crate) fn catch_plan(&self, statement: &Stmt) -> Result<&CatchPlan<'a>, Frontier> {
        if !self.matches_current() { return Err(Frontier::new("jvm_stale_body", "catch body changed")); }
        self.catches.iter().find(|plan| plan.is_statement(statement)).ok_or_else(|| Frontier::new("jvm_catch_completion", "statement has no exact bound catch plan"))
    }
    pub(crate) fn has_scoped_completion(&self) -> bool { !self.catches.is_empty() }
    pub(crate) fn own_field(&self, name: &str) -> Result<Option<&FieldKey>, Frontier> {
        own_field(&self.fields, name)
    }
}

/// Opaque borrowed provenance for assignment-boundary consumers. This token
/// certifies the unchanged algorithm only; it grants no member/conversion ABI.
/// Its owned environment was minted only after original javac completed without
/// ERROR diagnostics, including the original implicit assignment boundaries.
#[derive(Clone, Copy)]
pub(crate) struct CertifiedCurrentBody<'plan, 'body> {
    body: &'plan BodyPlan<'body>,
}
impl<'plan, 'body> CertifiedCurrentBody<'plan, 'body> {
    pub(crate) fn fragment(&self) -> BodyFragment<'body> {
        self.body.fragment
    }
    pub(crate) fn owner(&self) -> &'body TypeDecl {
        self.body.owner
    }
    pub(crate) fn program(&self) -> &'body Program {
        self.body.program
    }
    pub(crate) fn result_type(&self) -> &JavaType {
        &self.body.result
    }
    pub(crate) fn matches_current(&self) -> bool {
        self.body.matches_current() && self.body.frontiers.is_empty()
    }
    /// Only a checked conditional recipe can authorize transport from an exact
    /// arm into its attributed result. An outer return/store witness cannot.
    pub(crate) fn reference_conditional_arm_target(
        &self, conditional: &Expr, arm: &Expr,
    ) -> Option<JavaType> {
        if !self.matches_current() { return None; }
        let Expr::Ternary { origin, then_expr, else_expr, .. } = conditional else { return None; };
        if !std::ptr::eq(then_expr.as_ref(), arm) && !std::ptr::eq(else_expr.as_ref(), arm) {
            return None;
        }
        let Route::Planned(Operation::ReferenceConditional(plan)) = self.body.operation(conditional) else { return None; };
        if origin.original_site() != Some(plan.original_site()) { return None; }
        Some(plan.result_type().clone())
    }
    pub(crate) fn direct_field_rhs(&self, expression: &Expr) -> Option<&'body FieldDecl> {
        if !self.matches_current() {
            return None;
        }
        match self.body.fragment {
            BodyFragment::FieldRhs { field, value }
            | BodyFragment::ConstructorFinalRhs { field, value, .. }
            | BodyFragment::InitializerFinalRhs { field, value, .. }
                if std::ptr::eq(value, expression) =>
            {
                Some(field)
            }
            _ => None,
        }
    }
    /// Exact current SOURCE declaration of a checked field place. This does not
    /// grant a store, final write, reference conversion or platform field access.
    pub(crate) fn source_field_target(&self, expression: &Expr) -> Option<&'body FieldDecl> {
        if !self.matches_current() { return None; }
        let operation = self.body.operation(expression);
        let key = match &operation {
            Route::Planned(Operation::Field(key)) => key,
            Route::Planned(Operation::SelectedField(field)) => field.key(),
            _ => return None,
        };
        let original = key.original()?;
        fn collect<'p>(types: &'p [TypeDecl], id: &OriginalDeclarationId, fields: &mut Vec<&'p FieldDecl>) {
            for owner in types {
                for member in &owner.members {
                    match member {
                        Member::Field(field) if field.original_type_use.as_ref().is_some_and(|ty| ty.declaration() == id) => fields.push(field),
                        Member::Type(child) => collect(std::slice::from_ref(child), id, fields),
                        _ => {}
                    }
                }
            }
        }
        let mut fields=Vec::new();
        collect(&self.body.program.types,original,&mut fields);
        (fields.len()==1).then(|| fields[0])
    }
    pub(crate) fn catch_parameter(&self, clause: &CatchClause) -> Option<(crate::binding_id::BindingId, JavaType)> {
        if !self.matches_current() { return None; }
        self.body.catches.iter().flat_map(|plan| plan.handlers()).find(|handler| std::ptr::eq(handler.clause(), clause))
            .map(|handler| (handler.binding().clone(), handler.logical_type().clone()))
    }
    pub(crate) fn lambda_frame(&self) -> Option<(&[BodyParameterView], &JavaType)> {
        if !self.matches_current() || !matches!(self.body.fragment,BodyFragment::LambdaBody {..}) {return None}
        self.body.lambda_body.as_ref().map(|_|(self.body.parameters.as_slice(), &self.body.result))
    }
    pub(crate) fn return_target(&self, expression: &Expr) -> Option<&'plan JavaType> {
        if !self.matches_current() {
            return None;
        }
        if let Some(scope)=&self.body.lambda_body {return scope.is_reference_return(expression).then_some(&self.body.result);}
        let BodyFragment::Method(method) = self.body.fragment else {
            return None;
        };
        fn contains(statements: &[Stmt], expression: &Expr) -> bool {
            statements.iter().any(|statement| match statement {
                Stmt::Return(Some(value)) => std::ptr::eq(value, expression),
                Stmt::Block(block)
                | Stmt::LabeledBlock { body: block, .. }
                | Stmt::While { body: block, .. }
                | Stmt::DoWhile { body: block, .. }
                | Stmt::EnhancedFor { body: block, .. } => contains(&block.statements, expression),
                Stmt::If {
                    then_block,
                    else_block,
                    ..
                } => {
                    contains(&then_block.statements, expression)
                        || else_block
                            .as_ref()
                            .is_some_and(|block| contains(&block.statements, expression))
                }
                Stmt::For { init, body, .. } => {
                    contains(init, expression) || contains(&body.statements, expression)
                }
                Stmt::Switch { cases, .. } => cases
                    .iter()
                    .any(|case| contains(&case.statements, expression)),
                Stmt::Try { body, catches, .. } => contains(&body.statements, expression)
                    || catches.iter().any(|clause| contains(&clause.body.statements, expression)),
                _ => false,
            })
        }
        contains(&method.body.as_ref()?.statements, expression).then_some(&method.return_type)
    }
}

fn current_owner_in_program(program: &Program, owner: &TypeDecl) -> bool {
    fn visit(types: &[TypeDecl], owner: &TypeDecl) -> bool {
        types.iter().any(|ty|std::ptr::eq(ty,owner)||ty.members.iter().any(|member|matches!(member,Member::Type(child)if visit(std::slice::from_ref(child),owner))))
    }
    visit(&program.types, owner)
}
fn statement_roots<'a>(statements: &'a [Stmt], out: &mut Vec<&'a Expr>) {
    for statement in statements {
        match statement {
            Stmt::VarDecl { initializer, .. } | Stmt::Return(initializer) => {
                out.extend(initializer.iter())
            }
            Stmt::Assign { target, value } => {
                out.push(target);
                out.push(value);
            }
            Stmt::Expr(value) | Stmt::Throw(value) => out.push(value),
            Stmt::Block(body) | Stmt::LabeledBlock { body, .. } => {
                statement_roots(&body.statements, out)
            }
            Stmt::If {
                condition,
                then_block,
                else_block,
            } => {
                out.push(condition);
                statement_roots(&then_block.statements, out);
                if let Some(block) = else_block {
                    statement_roots(&block.statements, out);
                }
            }
            Stmt::While {
                condition, body, ..
            }
            | Stmt::DoWhile {
                condition, body, ..
            } => {
                out.push(condition);
                statement_roots(&body.statements, out);
            }
            Stmt::For {
                init,
                condition,
                update,
                body,
                ..
            } => {
                statement_roots(init, out);
                out.extend(condition.iter());
                out.extend(update);
                statement_roots(&body.statements, out);
            }
            Stmt::EnhancedFor { iterable, body, .. } => {
                out.push(iterable);
                statement_roots(&body.statements, out);
            }
            Stmt::Switch { selector, cases } => {
                out.push(selector);
                for case in cases {
                    for label in &case.labels {
                        if let SwitchLabel::Expr(expr) = label {
                            out.push(expr);
                        }
                    }
                    statement_roots(&case.statements, out);
                }
            }
            Stmt::Try {
                resources,
                body,
                catches,
                finally_block,
            } => {
                statement_roots(resources, out);
                statement_roots(&body.statements, out);
                for catch in catches {
                    statement_roots(&catch.body.statements, out);
                }
                if let Some(block) = finally_block {
                    statement_roots(&block.statements, out);
                }
            }
            Stmt::ConstructorInvocation { args, .. } => out.extend(args),
            _ => {}
        }
    }
}
fn collect_expression<'a>(expr: &'a Expr, out: &mut Vec<&'a Expr>) {
    out.push(expr);
    match expr {
        Expr::FieldAccess(receiver, _, _)
        | Expr::Unary { expr: receiver, .. }
        | Expr::Cast { expr: receiver, .. }
        | Expr::InstanceOf { expr: receiver, .. } => collect_expression(receiver, out),
        Expr::ArrayAccess(array, index)
        | Expr::Binary {
            left: array,
            right: index,
            ..
        } => {
            collect_expression(array, out);
            collect_expression(index, out);
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            collect_expression(condition, out);
            collect_expression(then_expr, out);
            collect_expression(else_expr, out);
        }
        Expr::Call { receiver, args, .. }
        | Expr::New {
            qualifier: receiver,
            args,
            ..
        } => {
            if let Some(receiver) = receiver {
                collect_expression(receiver, out);
            }
            for arg in args {
                collect_expression(arg, out);
            }
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            for value in dimensions {
                collect_expression(value, out);
            }
            if let Some(values) = initializer {
                for value in values {
                    collect_expression(value, out);
                }
            }
        }
        Expr::ArrayInitializer(values) => {
            for value in values {
                collect_expression(value, out);
            }
        }
        Expr::Switch { selector, cases } => {
            collect_expression(selector, out);
            for case in cases {
                collect_expression(&case.value, out);
            }
        }
        Expr::MethodReference {
            receiver: Some(receiver),
            ..
        } => collect_expression(receiver, out),
        _ => {}
    }
}
fn validate_statement_world(statements: &[Stmt]) -> Result<(), Frontier> {
    for statement in statements {
        match statement {
            Stmt::Try { resources, body, catches, finally_block } => {
                if !resources.is_empty() || finally_block.is_some() || catches.is_empty() {
                    return Err(Frontier::new("jvm_try_completion", "resources/finally need a complete JVM pending-completion contract"));
                }
                validate_statement_world(&body.statements)?;
                for catch in catches { validate_statement_world(&catch.body.statements)?; }
            }
            Stmt::Block(block)
            | Stmt::LabeledBlock { body: block, .. }
            | Stmt::While { body: block, .. }
            | Stmt::DoWhile { body: block, .. }
            | Stmt::EnhancedFor { body: block, .. } => validate_statement_world(&block.statements)?,
            Stmt::If {
                then_block,
                else_block,
                ..
            } => {
                validate_statement_world(&then_block.statements)?;
                if let Some(block) = else_block {
                    validate_statement_world(&block.statements)?;
                }
            }
            Stmt::For { init, body, .. } => {
                validate_statement_world(init)?;
                validate_statement_world(&body.statements)?;
            }
            Stmt::Switch { cases, .. } => {
                for case in cases {
                    validate_statement_world(&case.statements)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}
fn validate_fragment<'a>(
    owner: &'a TypeDecl,
    fragment: BodyFragment<'a>,
    context: &OriginalExecutableContext,
    constructor_argument: Option<&constructor_argument_ops::ConstructorArgumentPlan>,
    lambda_body: Option<&functional_body_ops::LambdaBodyScope>,
) -> Result<(JavaType, Vec<&'a Expr>), Frontier> {
    match fragment {
        BodyFragment::Method(method) => {
            if let Some(body) = &method.body {
                validate_statement_world(&body.statements)?;
            }
        }
        BodyFragment::ConstructorStatements { statements, .. }
        | BodyFragment::InitializerStatements { statements, .. } => {
            validate_statement_world(statements)?
        }
        BodyFragment::StaticBlock { block, .. } => {
            validate_statement_world(&block.block.statements)?
        }
        _ => {}
    }
    let origin = owner_id(owner)?;
    let mut roots = vec![];
    let require_callable = |id: &OriginalDeclarationId| {
        if context == &OriginalExecutableContext::NamedCallable(id.clone()) {
            Ok(())
        } else {
            Err(Frontier::new(
                "jvm_context_origin",
                "named callable differs from exact executable context",
            ))
        }
    };
    let result = match fragment {
        BodyFragment::LambdaBody {lambda} => {
            let scope=lambda_body.ok_or_else(||Frontier::new("jvm_lambda_body","missing genuine lambda body scope"))?;
            if !scope.matches_current(lambda) {return Err(Frontier::new("jvm_lambda_body","lambda scope differs"));}
            let Expr::Lambda {body,..}=lambda else {return Err(Frontier::new("jvm_lambda_body","unsupported lambda body"));};
            match body {
                LambdaBody::Expr(value)=>roots.push(value.as_ref()),
                LambdaBody::Block(block)=>{validate_statement_world(&block.statements)?;statement_roots(&block.statements,&mut roots);},
            }
            scope.result_type().clone()
        }
        BodyFragment::Method(method) => {
            if !owner
                .members
                .iter()
                .any(|member| matches!(member,Member::Method(m)if std::ptr::eq(m,method)))
            {
                return Err(Frontier::new(
                    "jvm_fragment_origin",
                    "method is not actual owner member",
                ));
            }
            let original = method
                .original_type_context
                .as_ref()
                .and_then(|index| index.named_declaration_at(method.span, "method_declaration"))
                .filter(|id| id.is_direct_method_of(origin))
                .ok_or_else(|| {
                    Frontier::new(
                        "jvm_fragment_origin",
                        "method has another original declaring owner",
                    )
                })?;
            require_callable(original)?;
            let body = method.body.as_ref().ok_or_else(|| {
                Frontier::new(
                    "jvm_fragment_body",
                    "abstract/native method has no Rust algorithm body",
                )
            })?;
            statement_roots(&body.statements, &mut roots);
            method.return_type.clone()
        }
        BodyFragment::ConstructorArgument { constructor, chain_kind, argument_index, value } => {
            let original = constructor.original_type_context.as_ref()
                .and_then(|index| index.named_declaration_at(constructor.span, "constructor_declaration"))
                .filter(|id| id.is_direct_constructor_of(origin))
                .ok_or_else(|| Frontier::new("jvm_constructor_argument", "argument lacks exact constructor declaration"))?;
            require_callable(original)?;
            let phases = crate::constructor_plan::constructor_phases(owner, constructor)
                .map_err(|error| Frontier::new("jvm_constructor_argument", format!("{error:?}")))?;
            if !matches!(phases.chain, crate::constructor_plan::ConstructorChainEntry::Explicit { kind, args, .. }
                if kind == chain_kind && args.get(argument_index).is_some_and(|actual| std::ptr::eq(actual, value))) {
                return Err(Frontier::new("jvm_constructor_argument", "argument is not the exact indexed current constructor chain operand"));
            }
            let recipe = constructor_argument.ok_or_else(|| Frontier::new("jvm_constructor_argument", "missing genuine argument conversion plan"))?;
            roots.push(value);
            recipe.result_type().clone()
        }
        BodyFragment::ConstructorStatements {
            constructor,
            action_index,
            statements,
        } => {
            let planned = crate::jvm_constructor_actions::plan(owner, constructor)
                .map_err(|e| Frontier::new("jvm_constructor_fragment", format!("{e:?}")))?;
            require_callable(planned.original())?;
            if !matches!(planned.actions().get(action_index),Some(crate::jvm_constructor_actions::Action::Statements{phase:crate::jvm_constructor_actions::Phase::Body,statements:actual})if actual.len()==statements.len()&&std::ptr::eq(actual.as_ptr(),statements.as_ptr()))
            {
                return Err(Frontier::new(
                    "jvm_constructor_fragment",
                    "statements differ from exact constructor action",
                ));
            }
            statement_roots(statements, &mut roots);
            JavaType::Void
        }
        BodyFragment::ConstructorFinalRhs {
            constructor,
            action_index,
            field,
            value,
        } => {
            let planned = crate::jvm_constructor_actions::plan(owner, constructor)
                .map_err(|e| Frontier::new("jvm_constructor_fragment", format!("{e:?}")))?;
            require_callable(planned.original())?;
            if !matches!(planned.actions().get(action_index),Some(crate::jvm_constructor_actions::Action::FinalStore{phase:crate::jvm_constructor_actions::Phase::Body,field:actual,value:rhs})if std::ptr::eq(*actual,field)&&std::ptr::eq(*rhs,value))
            {
                return Err(Frontier::new(
                    "jvm_constructor_fragment",
                    "RHS differs from immediate declaring final action",
                ));
            }
            roots.push(value);
            field.ty.clone()
        }
        BodyFragment::FieldRhs { field, value } => {
            if !owner
                .members
                .iter()
                .any(|member| matches!(member,Member::Field(f)if std::ptr::eq(f,field)))
                || !field
                    .initializer
                    .as_ref()
                    .is_some_and(|expr| std::ptr::eq(expr, value))
            {
                return Err(Frontier::new(
                    "jvm_fragment_origin",
                    "RHS is not actual current field initializer",
                ));
            }
            let id = field
                .original_type_use
                .as_ref()
                .map(|u| u.declaration())
                .filter(|id| id.is_direct_field_of(origin))
                .ok_or_else(|| {
                    Frontier::new(
                        "jvm_field_origin",
                        "field initializer has wrong original owner",
                    )
                })?;
            if !matches!(context,OriginalExecutableContext::FieldInitializer{field:actual,..}if actual==id)
            {
                return Err(Frontier::new(
                    "jvm_context_origin",
                    "field initializer context differs",
                ));
            }
            roots.push(value);
            field.ty.clone()
        }
        BodyFragment::InitializerStatements {
            initializer,
            action_index,
            statements,
        } => {
            let actions =
                crate::jvm_constructor_actions::initializer_actions(owner, initializer)
                    .map_err(|e| Frontier::new("jvm_initializer_fragment", format!("{e:?}")))?;
            if !matches!(context,OriginalExecutableContext::InitializerBlock{owner:actual,span,is_static:false,..}if actual==origin&&*span==initializer.span())
            {
                return Err(Frontier::new(
                    "jvm_context_origin",
                    "instance block context differs",
                ));
            }
            if !matches!(actions.get(action_index),Some(crate::jvm_constructor_actions::Action::Statements{statements:actual,..})if actual.len()==statements.len()&&std::ptr::eq(actual.as_ptr(),statements.as_ptr()))
            {
                return Err(Frontier::new(
                    "jvm_initializer_fragment",
                    "instance statements differ",
                ));
            }
            statement_roots(statements, &mut roots);
            JavaType::Void
        }
        BodyFragment::InitializerFinalRhs {
            initializer,
            action_index,
            field,
            value,
        } => {
            let actions =
                crate::jvm_constructor_actions::initializer_actions(owner, initializer)
                    .map_err(|e| Frontier::new("jvm_initializer_fragment", format!("{e:?}")))?;
            if !matches!(context,OriginalExecutableContext::InitializerBlock{owner:actual,span,is_static:false,..}if actual==origin&&*span==initializer.span())
            {
                return Err(Frontier::new(
                    "jvm_context_origin",
                    "instance final context differs",
                ));
            }
            if !matches!(actions.get(action_index),Some(crate::jvm_constructor_actions::Action::FinalStore{field:actual,value:rhs,..})if std::ptr::eq(*actual,field)&&std::ptr::eq(*rhs,value))
            {
                return Err(Frontier::new(
                    "jvm_initializer_fragment",
                    "instance final RHS differs",
                ));
            }
            roots.push(value);
            field.ty.clone()
        }
        BodyFragment::StaticBlock { block, ordinal } => {
            if !owner
                .static_init_blocks
                .get(ordinal)
                .is_some_and(|actual| std::ptr::eq(actual, block))
            {
                return Err(Frontier::new(
                    "jvm_static_fragment",
                    "static block is not actual owner slot",
                ));
            }
            if !matches!(context,OriginalExecutableContext::InitializerBlock{owner:actual,is_static:true,..}if actual==origin)
            {
                return Err(Frontier::new(
                    "jvm_context_origin",
                    "static block context differs",
                ));
            }
            let parsed = crate::parser::parse_java_source(context.original_source());
            let mut contexts=parsed.original_syntax.executable_contexts().iter().filter(|ctx|matches!(ctx,OriginalExecutableContext::InitializerBlock{owner:actual,is_static:true,..}if actual==origin)).collect::<Vec<_>>();
            contexts.sort_by_key(|context| context.source_span().start());
            if contexts.get(ordinal).copied() != Some(context) {
                return Err(Frontier::new(
                    "jvm_context_origin",
                    "static block original ordinal differs",
                ));
            }
            statement_roots(&block.block.statements, &mut roots);
            JavaType::Void
        }
    };
    Ok((result, roots))
}
fn own_field<'a>(
    fields: &'a [(String, String, FieldKey)],
    name: &str,
) -> Result<Option<&'a FieldKey>, Frontier> {
    let mut rows = fields
        .iter()
        .filter(|(current, original, _)| current == name || original == name);
    let row = rows.next();
    if rows.next().is_some() {
        return Err(Frontier::new(
            "jvm_ambiguous_field",
            "multiple original fields match",
        ));
    }
    let key = row.map(|(_, _, key)| key);
    if key.is_some_and(|key| key.is_volatile()) {
        return Err(Frontier::new("jvm_volatile_field", "JNI field access Java volatile ordering has not been established"));
    }
    Ok(key)
}
/// Component identities cannot be inferred from the selected method's module.
/// These two bootstrap language identities are fixed; SOURCE identities come
/// only from the actual expected-definition census, never from a binary name.
fn vararg_component(census: &MetadataCensus, descriptor: &str) -> Result<ClassKey, Frontier> {
    let mut sources = census
        .classes
        .iter()
        .filter(|source| source.key.descriptor == descriptor);
    if let Some(source) = sources.next() {
        if sources.next().is_some() || source.key.source_owner.is_none() {
            return Err(Frontier::new(
                "jvm_vararg_component",
                "ambiguous SOURCE component identity",
            ));
        }
        return Ok(source.key.clone());
    }
    match descriptor {
        "Ljava/lang/Object;" => Ok(ClassKey::platform("java.lang.Object", "java.base")),
        "Ljava/lang/String;" => Ok(ClassKey::platform("java.lang.String", "java.base")),
        _ => Err(Frontier::new(
            "jvm_vararg_component",
            "reference component needs actual original Class/module identity beyond a descriptor",
        )),
    }
}
fn plan_invocation_adaptation(
    census: &MetadataCensus,
    declared: &classfile::MethodDescriptor,
    receipt: crate::original_java_authority::VerifiedInvocationAdaptation<'_>,
    count: usize,
) -> Result<(Vec<CallArgumentConversion>, Option<ExpandedArguments>), Frontier> {
    if let Some(reason) = receipt.frontier() {
        return Err(Frontier::new("jvm_argument_conversion", reason));
    }
    let expanded = match receipt.arity() {
        InvocationArity::Fixed if declared.parameters().len() == count => None,
        InvocationArity::Expanded
            if receipt.fixed_argument_count() <= count
                && declared.parameters().len() == receipt.fixed_argument_count() + 1 =>
        {
            let element =
                classfile::field_descriptor(receipt.vararg_component_descriptor().ok_or_else(
                    || Frontier::new("jvm_varargs", "missing component descriptor"),
                )?)?;
            let array = receipt
                .vararg_array_descriptor()
                .ok_or_else(|| Frontier::new("jvm_varargs", "missing array descriptor"))?;
            if declared
                .parameters()
                .last()
                .map(ValueType::descriptor)
                .as_deref()
                != Some(array)
                || array != format!("[{}", element.descriptor())
            {
                return Err(Frontier::new(
                    "jvm_varargs",
                    "declared array/component differs from verified expansion",
                ));
            }
            let component = if element.is_reference() {
                Some(vararg_component(census, &element.descriptor())?)
            } else if element == ValueType::Primitive(PrimitiveType::Char) {
                None
            } else {
                return Err(Frontier::new(
                    "jvm_vararg_array_lane",
                    "runtime array mechanics currently support char and reference components",
                ));
            };
            Some(ExpandedArguments {
                fixed: receipt.fixed_argument_count(),
                element,
                component,
            })
        }
        _ => {
            return Err(Frontier::new(
                "jvm_varargs",
                "unsupported invocation arity/shape",
            ));
        }
    };
    if receipt.conversions().len() != count {
        return Err(Frontier::new(
            "jvm_argument_conversion",
            "missing operand conversion recipes",
        ));
    }
    let conversions = receipt
        .conversions()
        .iter()
        .enumerate()
        .map(|(index, conversion)| {
            let expected = if let Some(expansion) = &expanded {
                if index >= expansion.fixed {
                    &expansion.element
                } else {
                    &declared.parameters()[index]
                }
            } else {
                &declared.parameters()[index]
            };
            plan_argument_conversion(conversion, expected)
        })
        .collect::<Result<Vec<_>, Frontier>>()?;
    Ok((conversions, expanded))
}
fn plan_argument_conversion(
    conversion: &crate::original_java_authority::ArgumentConversion,
    expected: &ValueType,
) -> Result<CallArgumentConversion, Frontier> {
    let source = if conversion.source_descriptor() == "NULL" {
        None
    } else {
        Some(classfile::field_descriptor(conversion.source_descriptor())?)
    };
    let target = classfile::field_descriptor(conversion.target_descriptor())?;
    // Generic formal reference widening changes only the nominal descriptor;
    // all references still retain the same actual JVM header.
    if !target.method_supported()
        || source.as_ref().is_some_and(|source| !source.method_supported())
        || !(*expected == target || expected.is_reference() && target.is_reference())
    {
        return Err(Frontier::new(
            "jvm_argument_conversion",
            "unsupported conversion lane or declared formal mismatch",
        ));
    }
    let bridge = conversion
        .bridge()
        .map(|bridge| {
            let descriptor = classfile::method_descriptor(bridge.descriptor())?;
            if !descriptor.parameters().iter().all(ValueType::method_supported)
                || !descriptor.result().method_supported()
            {
                return Err(Frontier::new(
                    "jvm_argument_conversion",
                    "boxing bridge needs unsupported JNI lane",
                ));
            }
            Ok(MemberKey {
                owner: ClassKey::platform(bridge.binary_owner(), bridge.module()),
                name: bridge.name().into(),
                descriptor: bridge.descriptor().into(),
                mode: if bridge.is_static() {
                    InvocationMode::Static
                } else {
                    InvocationMode::Virtual
                },
                source_declaration: None,
                public_interface: None,
                source_reference: None,
            })
        })
        .transpose()?;
    if conversion.kind() == ArgumentConversionKind::PrimitiveWiden
        && !(source.as_ref() == Some(&ValueType::Primitive(PrimitiveType::Char))
            && target == ValueType::Primitive(PrimitiveType::Int))
    {
        return Err(Frontier::new(
            "jvm_argument_conversion",
            "primitive widening currently supports char to int only",
        ));
    }
    if conversion.kind() == ArgumentConversionKind::UnboxWiden {
        let result = classfile::method_descriptor(
            bridge
                .as_ref()
                .ok_or_else(|| {
                    Frontier::new("jvm_argument_conversion", "missing unbox bridge")
                })?
                .descriptor(),
        )?;
        if result.result() != &ValueType::Primitive(PrimitiveType::Char)
            || target != ValueType::Primitive(PrimitiveType::Int)
        {
            return Err(Frontier::new(
                "jvm_argument_conversion",
                "unbox widening currently supports Character to int only",
            ));
        }
    }
    Ok(CallArgumentConversion {
        kind: conversion.kind(),
        source,
        target,
        bridge,
    })

}
fn selected_call(input: &BodyInput<'_>, expr: &Expr, is_new: bool) -> Result<CallPlan, Frontier> {
    let (selected, args, current, adaptation) = if let Expr::Call {
        origin,
        name,
        args,
        resolved,
        ..
    } = expr
    {
        let site = origin.original_site().ok_or_else(|| {
            Frontier::new(
                "jvm_call_origin",
                "synthetic/current call has no exact original site",
            )
        })?;
        if site.original_name() != name {
            return Err(Frontier::new(
                "jvm_call_origin",
                "current method name differs from original site",
            ));
        }
        let selected_and_adaptation = if let Some(queries) = input.queries {
            queries.method_selection_and_adaptation(input.unit, input.context, site)?
        } else {
            match input.environment.method_selection(input.unit, input.context, site)? {
                Some(selected) => Some((selected, input.environment.method_invocation_adaptation(
                    input.unit, input.context, site,
                )?)),
                None => None,
            }
        };
        let (selected, adaptation) = selected_and_adaptation
            .ok_or_else(|| {
                Frontier::new(
                    "jvm_method_selection",
                    "no original selected method at this context/site",
                )
            })?;
        if resolved
            .as_ref()
            .is_some_and(|call| !call.invocation_is_consistent())
        {
            return Err(Frontier::new(
                "jvm_call_current",
                "current selected invocation is inconsistent",
            ));
        }
        (
            selected,
            args.as_slice(),
            resolved.as_ref().map(|call| &call.return_type),
            adaptation,
        )
    } else if let Expr::New {
        origin,
        args,
        body: None,
        qualifier: None,
        resolved,
        ..
    } = expr
    {
        let site = origin
            .source_span()
            .ok_or_else(|| Frontier::new("jvm_new_origin", "new has no original site"))?;
        let selected_and_adaptation = if let Some(queries) = input.queries {
            queries.constructor_new_selection_and_adaptation_in_context(input.unit, input.context, site)?
        } else {
            match input.environment.constructor_new_selection_in_context(input.unit, input.context, site)? {
                Some(selected) => Some((selected, input.environment.constructor_invocation_adaptation(
                    input.unit, input.context, site,
                )?)),
                None => None,
            }
        };
        let (selected, adaptation) = selected_and_adaptation
            .ok_or_else(|| {
                Frontier::new(
                    "jvm_constructor_selection",
                    "no original selected constructor at this context/site",
                )
            })?;
        if resolved
            .as_ref()
            .is_some_and(|call| !call.invocation_is_consistent())
        {
            return Err(Frontier::new(
                "jvm_new_current",
                "current selected constructor is inconsistent",
            ));
        }
        (
            selected,
            args.as_slice(),
            None,
            adaptation,
        )
    } else {
        return Err(Frontier::new(
            "jvm_call_origin",
            "unsupported current call/new form",
        ));
    };
    if selected.context() != input.context
        || selected.caller_binary_owner()
            != input
                .owner
                .source_names
                .as_ref()
                .ok_or_else(|| Frontier::new("jvm_owner_origin", "missing source names"))?
                .binary
    {
        return Err(Frontier::new(
            "jvm_call_context",
            "original caller owner differs from fragment",
        ));
    }
    if is_new != (selected.invocation_mode() == InvocationMode::Constructor) {
        return Err(Frontier::new(
            "jvm_call_mode",
            "new/method original invocation mode mismatch",
        ));
    }
    // JNI supplies no original lexical Java caller. These actual JDK entries
    // carry @CallerSensitive in the selected JDK and need a separate lexical
    // adapter/loader/access contract; header transport alone cannot grant it.
    if selected.target_origin()=="CLASS" && selected.target_module()=="java.base"
        && matches!((selected.target_binary_owner(),selected.name()),
            ("java.lang.Class","forName"|"newInstance")
            |("java.lang.reflect.Constructor","newInstance")
            |("java.lang.reflect.Method","invoke")) {
        return Err(Frontier::new("jvm_caller_sensitive",
            "selected caller-sensitive JDK invocation requires an original lexical-caller/loader/access recipe"));
    }
    let public_interface=PublicInterfaceReceipt::selected(selected,input.census)?;
    let descriptor = classfile::method_descriptor(selected.declared_erasure_descriptor())?;
    let instantiated = classfile::method_descriptor(selected.instantiated_descriptor())?;
    let mut reference_helpers = Vec::new();
    let mut completed_result = descriptor.result().clone();
    let mut completed_string = false;
    if !is_new && descriptor.result().descriptor()=="Ljava/lang/String;" {
        if let (Some(queries),Some(declaration))=(input.queries,selected.target_source_declaration()) {
            completed_string=queries.declared_method_return_for_declaration(declaration)?
                .is_some_and(|selection|selection.selected().is_jdk_string());
        }
    }
    // A secondary-bound CHECKCAST can be required even when the erased
    // declared and instantiated result descriptors are identical.
    let needs_result_use = !is_new
        && matches!(descriptor.result(), ValueType::Reference(_));
    if needs_result_use || descriptor.result() != instantiated.result() {
        let missing = || Frontier::new(
            "jvm_invocation_result_cast",
            "reference invocation result needs a separate original checked-result proof",
        );
        if is_new || !matches!(descriptor.result(), ValueType::Reference(_)) {
            return Err(missing());
        }
        let Expr::Call { origin, .. } = expr else { return Err(missing()); };
        let site = origin.original_site().ok_or_else(missing)?;
        let queries = input.queries.ok_or_else(missing)?;
        let receipt = queries.result_use_for_selected(input.unit, input.context, site, selected)?
            .ok_or_else(missing)?;
        if receipt.declared_result_descriptor() != descriptor.result().descriptor()
            || receipt.logical_result_descriptor() != selected.invocation_result_descriptor()
        {
            return Err(Frontier::new("jvm_invocation_result_cast", "result-use receipt differs from selected physical/logical result"));
        }
        // Exact same-call original logical graph, including JDK results; an
        // erased descriptor or current JavaType cannot mint String identity.
        completed_string |= receipt.logical_type().is_jdk_string();
        completed_result = classfile::field_descriptor(receipt.logical_result_descriptor())?;
        if !matches!(completed_result, ValueType::Reference(_)) {
            return Err(Frontier::new("jvm_invocation_result_cast", "primitive/unboxing completion requires its own proof"));
        }
        match receipt.kind() {
            crate::original_java_authority::ResultUseKind::NoCheck => {
                if !receipt.targets().is_empty() { return Err(missing()); }
            }
            crate::original_java_authority::ResultUseKind::ReferenceTape => {
                input.census.helpers.validate_environment(input.environment)?;
                if receipt.targets().is_empty() { return Err(missing()); }
                completed_string |= receipt.targets().iter().any(|target|
                    target.component_binary()=="java.lang.String" && target.component_module()=="java.base"
                    && target.origin()=="CLASS" && target.array_depth()==0
                    && target.source_declaration().is_none());
                for target in receipt.targets() {
                    let helper = input.census.helpers.method_for_target(target).ok_or_else(|| {
                        Frontier::new("jvm_cast_helper", "original result cast has no authenticated helper in this definition closure")
                    })?;
                    if helper.operation() != crate::jvm_cast_helpers::HelperOperation::CheckCast {
                        return Err(Frontier::new("jvm_cast_helper", "result completion requires a cast-only helper"));
                    }
                    input.census.helpers.validate_member(helper.owner(), helper.name(), helper.descriptor())?;
                    reference_helpers.push(MemberKey {
                        owner: ClassKey::compiler_only(helper.owner()),
                        name: helper.name().into(),
                        descriptor: helper.descriptor().into(),
                        mode: InvocationMode::Static,
                        source_declaration: None,
                        public_interface: None,
                source_reference: None,
                    });
                }
            }
        }
    }
    let adaptation = adaptation.ok_or_else(|| {
        Frontier::new(
            "jvm_argument_conversion",
            "selected invocation has no genuine original applicability/conversion receipt",
        )
    })?;
    let (conversions, expanded) =
        plan_invocation_adaptation(input.census, &descriptor, adaptation, args.len())?;
    if !descriptor.parameters().iter().all(ValueType::method_supported) || !descriptor.result().method_supported()
    {
        return Err(Frontier::new(
            "jvm_value_lane",
            "selected member needs an unsupported primitive JNI value lane",
        ));
    }
    if let Some(current) = current {
        let actual =
            classfile::field_descriptor(selected.invocation_result_descriptor()).or_else(|_| {
                if selected.invocation_result_descriptor() == "V" {
                    Ok::<ValueType, String>(ValueType::Void)
                } else {
                    Err("invalid result descriptor".into())
                }
            })?;
        if !compatible_java(&actual, current) {
            return Err(Frontier::new(
                "jvm_call_current",
                "current result lost original primitive/reference family",
            ));
        }
    }
    let owner = input.census.selected_class(selected)?;
    let member = MemberKey {
        owner,
        name: if is_new {
            "<init>".into()
        } else {
            selected.name().into()
        },
        descriptor: selected.declared_erasure_descriptor().into(),
        mode: selected.invocation_mode(),
        source_declaration: selected.target_source_declaration().cloned(),
        public_interface,
        source_reference: None,
    };
    member.validate_interface_receipt()?;
    Ok(CallPlan {
        member,
        receiver_role: selected.receiver_role(),
        conversions,
        expanded,
        parameters: descriptor.parameters().to_vec(),
        raw_result: descriptor.result().clone(),
        reference_helpers,
        completed_string,
        result: if is_new {
            ValueType::Reference(format!(
                "L{};",
                selected.target_binary_owner().replace('.', "/")
            ))
        } else {
            completed_result
        },
    })
}
/// A deliberately closed subset of JLS constant strings. The general folder
/// also evaluates conditional dead branches, which is insufficient evidence for
/// Java constant-expression interning. Admit syntax first, then reuse its UTF16
/// arithmetic; no names, fields, casts, numbers or effectful branches enter.
fn closed_literal_string_add(expr: &Expr) -> Option<Vec<u16>> {
    fn closed(expr: &Expr) -> bool {
        match expr {
            Expr::Literal(Literal::String(_) | Literal::StringUtf16(_)) => true,
            Expr::Binary {
                op: BinaryOp::Add,
                left,
                right,
            } => closed(left) && closed(right),
            _ => false,
        }
    }
    if !matches!(
        expr,
        Expr::Binary {
            op: BinaryOp::Add,
            ..
        }
    ) || !closed(expr)
    {
        return None;
    }
    match crate::source_constant_values::fold_constant_expr(
        expr,
        &crate::source_constant_values::ConstantScope::new(),
    ) {
        Some(crate::source_constant_values::ConstantValue::String(units)) => Some(units),
        _ => None,
    }
}
fn plan_expression(
    input: &BodyInput<'_>,
    expr: &Expr,
    fields: &[(String, String, FieldKey)],
) -> Route {
    let planned: Result<Option<Operation>, Frontier> = (|| {
        if let Some(field) = field_ops::selected_field(input, expr)? {
            return Ok(Some(Operation::SelectedField(field)));
        }
        Ok(match expr {
            Expr::Lambda {..}=>Some(functional_create_ops::plan(input,expr)?),
            Expr::MethodReference {..}=>Some(reference_create_ops::plan(input,expr)?),
            Expr::Literal(Literal::Null) => Some(Operation::Null),
            Expr::Literal(Literal::String(value)) => {
                Some(Operation::StringLiteral(value.encode_utf16().collect()))
            }
            Expr::Literal(Literal::StringUtf16(value)) => {
                Some(Operation::StringLiteral(value.clone()))
            }
            Expr::Literal(_) => None,
            Expr::Binary {
                op: BinaryOp::Add, ..
            } => closed_literal_string_add(expr).map(Operation::StringLiteral),
            Expr::Var(_, _) => Some(Operation::Name),
            Expr::This => Some(Operation::This),
            Expr::FieldAccess(receiver, name, _) if matches!(receiver.as_ref(), Expr::This) => {
                Some(Operation::Field(
                    own_field(fields, name)?
                        .ok_or_else(|| {
                            Frontier::new("jvm_field_selection", "no exact own declaring field")
                        })?
                        .clone(),
                ))
            }
            Expr::FieldAccess(_, name, _) if name == "length" => Some(Operation::ArrayLength),
            Expr::FieldAccess(..) => {
                return Err(Frontier::new(
                    "jvm_field_selection",
                    "foreign/inherited receiver requires its original typed declaring-field selection",
                ));
            }
            Expr::Call { .. } => Some(Operation::Call(selected_call(input, expr, false)?)),
            Expr::New { .. } => Some(Operation::New(selected_call(input, expr, true)?)),
            Expr::ArrayAccess(..) => Some(Operation::ArrayRead),
            Expr::ArrayInitializer(_) => {
                let BodyFragment::FieldRhs { field, value } = input.fragment else {
                    return Err(Frontier::new(
                        "jvm_array_type",
                        "array initializer needs exact field descriptor or selected argument conversion",
                    ));
                };
                if !std::ptr::eq(value, expr) {
                    return Err(Frontier::new(
                        "jvm_array_type",
                        "nested array initializer component is unproved",
                    ));
                }
                let key = input.census.field(input.owner, field)?;
                let component = key.descriptor.strip_prefix('[').ok_or_else(|| {
                    Frontier::new("jvm_array_type", "field initializer is not array")
                })?;
                let element = classfile::field_descriptor(component)?;
                let class = if element.is_reference() {
                    Some(input.census.declared_field_component(input, field, &key)?)
                } else {
                    None
                };
                if !matches!(
                    element,
                    ValueType::Primitive(PrimitiveType::Char) | ValueType::Reference(_)
                ) {
                    return Err(Frontier::new(
                        "jvm_array_lane",
                        "only actual char/reference arrays are implemented",
                    ));
                }
                Some(Operation::ArrayInitializer {
                    element,
                    component: class,
                })
            }
            Expr::ClassLiteral(_, origin) => {
                let selection = if let Some(site)=origin.original_site() {
                    if input.provenance.is_none() {
                        return Err(Frontier::new("jvm_class_literal_type", "general literal site requires canonical prepared-body provenance"));
                    }
                    let queries=input.queries.ok_or_else(||Frontier::new("jvm_class_literal_type", "general literal site requires guarded original queries"))?;
                    queries.class_literal_selection(input.unit,input.context,site)?
                } else {
                    if input.provenance.is_some() { return Err(Frontier::new("jvm_class_literal_type", "prepared literal lost its original site")); }
                    let BodyFragment::FieldRhs { field,value }=input.fragment else {
                        return Err(Frontier::new("jvm_class_literal_type", "unprepared literal requires exact direct original field RHS"));
                    };
                    if !std::ptr::eq(value,expr) { return Err(Frontier::new("jvm_class_literal_type", "literal is outside direct field RHS")); }
                    if let Some(queries)=input.queries { queries.field_rhs_class_literal_selection(input.unit,input.context,field)? }
                    else { input.environment.field_rhs_class_literal_selection(input.unit,input.context,field)? }
                };
                let selected=selection.ok_or_else(||Frontier::new("jvm_class_literal_type", "missing exact original executable TYPE receipt"))?;
                let class = match selected.selected() {
                    crate::original_java_authority::OriginalJavaTypeSelection::Declared {
                        binary_name,
                        module,
                        origin: crate::original_java_authority::OriginalSelectedTypeOrigin::Class,
                        ..
                    } => ClassKey::platform(binary_name, module),
                    crate::original_java_authority::OriginalJavaTypeSelection::Declared {
                        binary_name,
                        origin: crate::original_java_authority::OriginalSelectedTypeOrigin::Source,
                        ..
                    } => {
                        let mut rows = input.census.classes.iter().filter(|class| {
                            class.key.binary_name().as_deref() == Some(binary_name.as_str())
                        });
                        let row = rows.next().ok_or_else(|| {
                            Frontier::new(
                                "jvm_class_literal_type",
                                "selected Source class is not defined in expected closure",
                            )
                        })?;
                        if rows.next().is_some() {
                            return Err(Frontier::new(
                                "jvm_class_literal_type",
                                "ambiguous Source class definition",
                            ));
                        }
                        row.key.clone()
                    }
                    crate::original_java_authority::OriginalJavaTypeSelection::Array(_) =>
                        ClassKey::from_jdk_array_literal_selection(selected.selected(),selected.erasure_descriptor())?,
                    _ => {
                        return Err(Frontier::new(
                            "jvm_class_literal_type",
                            "primitive/void class binding remains explicit frontier",
                        ));
                    }
                };
                if class.descriptor() != selected.erasure_descriptor() {
                    return Err(Frontier::new(
                        "jvm_class_literal_type",
                        "selected graph/descriptor disagreement",
                    ));
                }
                Some(Operation::ClassLiteral(class))
            }
            Expr::ArrayCreation { .. } => {
                return Err(Frontier::new(
                    "jvm_array_type",
                    "explicit array creation needs original component TYPE-site receipt",
                ));
            }
            Expr::Binary {
                op: BinaryOp::Eq | BinaryOp::Ne,
                ..
            } => Some(Operation::ReferenceIdentity),
            Expr::Binary { .. } | Expr::Unary { .. } => None,
            Expr::Cast {
                ty: JavaType::Primitive(_),
                ..
            } => Some(Operation::PrimitiveCast),
            Expr::Cast { .. } | Expr::InstanceOf { .. } => {
                Some(type_operation_ops::plan(input, expr)?)
            }
            Expr::Ternary { .. } => Some(conditional_ops::plan(input, expr)?),
            Expr::Super => {
                return Err(Frontier::new(
                    "jvm_super_value",
                    "super is only an authenticated special-call receiver",
                ));
            }
            _ => {
                return Err(Frontier::new(
                    "jvm_expression_frontier",
                    "unsupported JVM expression cannot use native lowering",
                ));
            }
        })
    })();
    match planned {
        Ok(Some(operation)) => Route::Planned(operation),
        Ok(None) => Route::DelegatePrimitive,
        Err(reason) => Route::Unsupported(reason),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Codec {
    BoxInt,
    UnboxInt,
    BoxBoolean,
    UnboxBoolean,
    BoxChar,
    UnboxChar,
    StringIntern,
}
pub(crate) fn codec_member(codec: Codec) -> MemberKey {
    let (owner, name, descriptor, mode) = match codec {
        Codec::BoxInt => (
            "java.lang.Integer",
            "valueOf",
            "(I)Ljava/lang/Integer;",
            InvocationMode::Static,
        ),
        Codec::UnboxInt => (
            "java.lang.Integer",
            "intValue",
            "()I",
            InvocationMode::Virtual,
        ),
        Codec::BoxBoolean => (
            "java.lang.Boolean",
            "valueOf",
            "(Z)Ljava/lang/Boolean;",
            InvocationMode::Static,
        ),
        Codec::UnboxBoolean => (
            "java.lang.Boolean",
            "booleanValue",
            "()Z",
            InvocationMode::Virtual,
        ),
        Codec::BoxChar => (
            "java.lang.Character",
            "valueOf",
            "(C)Ljava/lang/Character;",
            InvocationMode::Static,
        ),
        Codec::UnboxChar => (
            "java.lang.Character",
            "charValue",
            "()C",
            InvocationMode::Virtual,
        ),
        Codec::StringIntern => (
            "java.lang.String",
            "intern",
            "()Ljava/lang/String;",
            InvocationMode::Virtual,
        ),
    };
    MemberKey {
        owner: ClassKey::platform(owner, "java.base"),
        name: name.into(),
        descriptor: descriptor.into(),
        mode,
        source_declaration: None,
        public_interface: None,
                source_reference: None,
    }
}
pub(crate) fn abi_codec(ty: &JavaType, boxing: bool) -> Result<Option<Codec>, Frontier> {
    match ty {
        JavaType::Void => Ok(None),
        JavaType::Primitive(PrimitiveType::Int) => Ok(Some(if boxing {
            Codec::BoxInt
        } else {
            Codec::UnboxInt
        })),
        JavaType::Primitive(PrimitiveType::Boolean) => Ok(Some(if boxing {
            Codec::BoxBoolean
        } else {
            Codec::UnboxBoolean
        })),
        JavaType::Primitive(PrimitiveType::Char) => Ok(Some(if boxing {
            Codec::BoxChar
        } else {
            Codec::UnboxChar
        })),
        JavaType::Primitive(_) => Err(Frontier::new(
            "jvm_callback_codec",
            "unsupported callback primitive ABI",
        )),
        _ => Ok(None),
    }
}
impl BodyPlan<'_> {
    pub(crate) fn parameters(&self) -> &[BodyParameterView] {
        &self.parameters
    }
}
#[derive(Debug)]
pub(crate) struct MetadataPlan {
    classes: Vec<ClassKey>,
    fields: Vec<FieldKey>,
    methods: Vec<MemberKey>,
    constructors: Vec<MemberKey>,
}
impl MetadataPlan {
    pub(crate) fn for_bodies(
        census: &MetadataCensus,
        bodies: &[&BodyPlan<'_>],
    ) -> Result<Self, Frontier> {
        reference_create_ops::validate_closure(bodies)?;
        let mut classes = BTreeMap::new();
        let mut fields = BTreeMap::new();
        let mut methods = BTreeMap::new();
        let mut constructors = BTreeMap::new();
        let mut member = |key: MemberKey| {
            classes.insert(key.owner.sort_key(), key.owner.clone());
            if key.mode == InvocationMode::Constructor {
                constructors.insert(key.sort_key(), key);
            } else {
                methods.insert(key.sort_key(), key);
            }
        };
        for body in bodies {
            if !body.matches_current() {
                return Err(Frontier::new(
                    "jvm_stale_body",
                    "body changed before metadata binding",
                ));
            }
            let original = owner_id(body.owner)?;
            let source = census.source(original).ok_or_else(|| {
                Frontier::new("jvm_owner_origin", "body owner absent from census")
            })?;
            // The actual declaring Class also supplies callback entry checking.
            // Insert after the member closure is no longer borrowed below.
            for param in body.parameters() {
                if let Some(codec) = abi_codec(&param.ty, false)? {
                    member(codec_member(codec));
                }
            }
            if let Some(codec) = abi_codec(body.result_type(), true)? {
                member(codec_member(codec));
            }
            if let Some(conversion) = body.constructor_argument_conversion() {
                if let Some(bridge) = conversion.bridge() {
                    bridge.owner.require_declared_owner()?;
                    member(bridge.clone());
                }
            }
            for iteration in &body.iterations {
                for key in iteration.members() {
                    key.owner.require_declared_owner()?;
                    key.validate_interface_receipt()?;
                    if let Some(class)=key.owner.compiler_helper() {
                        census.helpers.validate_member(class,key.name(),key.descriptor())?;
                        if class.method_operation(key.name(),key.descriptor())?!=crate::jvm_cast_helpers::HelperOperation::CheckCast {
                            return Err(Frontier::new("jvm_iteration","element completion requires a checked cast helper"));
                        }
                    }
                    member(key.clone());
                }
            }
            for demand in &body.boolean_demands { member(demand.member()); }
            for entry in &body.expressions {
                match &entry.route {
                    Route::Planned(Operation::StringConcat(concat)) => {
                        for key in concat.members() { member(key.clone()); }
                    }
                    Route::Planned(Operation::Call(call) | Operation::New(call)) => {
                        call.member.owner.require_declared_owner()?;
                        member(call.member.clone());
                        for helper in &call.reference_helpers {
                            let class = helper.owner.compiler_helper().ok_or_else(|| Frontier::new(
                                "jvm_cast_helper", "checked completion lacks a compiler-owned helper class",
                            ))?;
                            census.helpers.validate_member(class, helper.name(), helper.descriptor())?;
                            if class.method_operation(helper.name(), helper.descriptor())? != crate::jvm_cast_helpers::HelperOperation::CheckCast {
                                return Err(Frontier::new("jvm_cast_helper", "result completion cannot bind a predicate helper"));
                            }
                            member(helper.clone());
                        }
                        for conversion in &call.conversions {
                            if let Some(bridge) = &conversion.bridge {
                                bridge.owner.require_declared_owner()?;
                                member(bridge.clone());
                            }
                        }
                    }
                    Route::Planned(Operation::FunctionalCreate {factory,..}) => {
                        let class=factory.owner.functional_helper().ok_or_else(||Frontier::new(
                            "jvm_functional_factory","factory lacks an opaque expected-definition key"))?;
                        census.functional_helpers.validate_member(class,factory.name(),factory.descriptor())?;
                        let descriptor=classfile::method_descriptor(factory.descriptor())?;
                        if factory.mode!=InvocationMode::Static || factory.source_declaration.is_some()
                            || factory.public_interface.is_some() || !descriptor.parameters().is_empty()
                            || !matches!(descriptor.result(),ValueType::Reference(_)) {
                            return Err(Frontier::new("jvm_functional_factory","factory metadata ABI disagrees"));
                        }
                        member(factory.clone());
                    }
                    Route::Planned(Operation::ReferenceCreate {factory,..})=> {
                        reference_create_ops::validate_member(census,factory)?;
                        member(factory.clone());
                    }
                    Route::Planned(Operation::StringLiteral(_)) => {
                        member(codec_member(Codec::StringIntern))
                    }
                    Route::Planned(Operation::ReferenceCast { helper: Some(helper) } | Operation::InstanceOf { helper }) => {
                        let class = helper.owner.compiler_helper().ok_or_else(|| Frontier::new(
                            "jvm_cast_helper", "reference operator lacks compiler-owned helper class",
                        ))?;
                        census.helpers.validate_member(class, helper.name(), helper.descriptor())?;
                        let expected = if matches!(&entry.route, Route::Planned(Operation::InstanceOf { .. })) {
                            crate::jvm_cast_helpers::HelperOperation::InstanceOf
                        } else { crate::jvm_cast_helpers::HelperOperation::CheckCast };
                        if class.method_operation(helper.name(), helper.descriptor())? != expected
                            || helper.mode != InvocationMode::Static
                        {
                            return Err(Frontier::new("jvm_cast_helper", "reference operator helper operation/ABI disagreement"));
                        }
                        member(helper.clone());
                    }
                    Route::Planned(Operation::SelectedField(selected)) => {
                        let field = selected.key();
                        field.owner.require_declared_owner()?;
                        if field.is_volatile() {
                            return Err(Frontier::new("jvm_volatile_field", "volatile field cannot bind without a checked ordering contract"));
                        }
                        if field.constant.is_none() {
                            fields.insert(field.sort_key(), field.clone());
                        } else if matches!(field.constant, Some(ConstantValue::String(_))) {
                            member(codec_member(Codec::StringIntern));
                        }
                    }
                    Route::Planned(Operation::Field(field)) => {
                        field.owner.require_declared_owner()?;
                        if field.is_volatile() {
                            return Err(Frontier::new("jvm_volatile_field", "volatile field cannot bind without a checked ordering contract"));
                        }
                        if field.constant.is_none() {
                            fields.insert(field.sort_key(), field.clone());
                        } else if matches!(field.constant, Some(ConstantValue::String(_))) {
                            member(codec_member(Codec::StringIntern));
                        }
                    }
                    Route::Planned(Operation::Name) => {
                        if let Expr::Var(name, _) = entry.expression {
                            if body.catches.iter().flat_map(|plan| plan.handlers()).any(|handler| handler.owns_name_at(entry.expression, name)) { continue; }
                            // Parameters are lexical throughout this exact body;
                            // a same-spelled own field is not read at these sites.
                            if body.parameters().iter().any(|parameter| parameter.name == *name || parameter.source_name == *name) { continue; }
                            if let Some(field) = body.own_field(name)? {
                                if field.constant.is_none() {
                                    fields.insert(field.sort_key(), field.clone());
                                } else if matches!(field.constant, Some(ConstantValue::String(_))) {
                                    member(codec_member(Codec::StringIntern));
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            let _ = source;
        }
        drop(member);
        for body in bodies {
            let source = census
                .source(owner_id(body.owner)?)
                .ok_or_else(|| Frontier::new("jvm_owner_origin", "body owner absent"))?;
            classes.insert(source.key.sort_key(), source.key.clone());
            for plan in &body.catches {
                for handler in plan.handlers() {
                    for class in handler.alternatives() {
                        class.require_declared_owner()?;
                        classes.insert(class.sort_key(), class.clone());
                    }
                }
            }
            for entry in &body.expressions {
                if let Route::Planned(Operation::Call(call) | Operation::New(call)) = &entry.route {
                    if let Some(component) = call
                        .expanded
                        .as_ref()
                        .and_then(|expanded| expanded.component.as_ref())
                    {
                        component.require_declared_owner()?;
                        classes.insert(component.sort_key(), component.clone());
                    }
                }
                if let Route::Planned(Operation::SelectedField(selected)) = &entry.route {
                    // Constant instance reads still need their actual Class for
                    // receiver/null checking; constants never bind/read a FieldID.
                    if selected.key().constant().is_none() || !selected.key().is_static() {
                        let class = selected.key().owner();
                        classes.insert(class.sort_key(), class.clone());
                    }
                }
                if let Route::Planned(Operation::ClassLiteral(class)) = &entry.route {
                    classes.insert(class.sort_key(), class.clone());
                }
                if let Route::Planned(Operation::ArrayInitializer {
                    component: Some(class),
                    ..
                }) = &entry.route
                {
                    class.require_declared_owner()?;
                    classes.insert(class.sort_key(), class.clone());
                }
            }
        }
        for field in fields.values() {
            field.owner.require_declared_owner()?;
            if !field.value_type()?.supported() {
                return Err(Frontier::new(
                    "jvm_field_lane",
                    "requested field has unsupported primitive JNI lane",
                ));
            }
            classes.insert(field.owner.sort_key(), field.owner.clone());
        }
        for member in methods.values().chain(constructors.values()) {
            member.owner.require_declared_owner()?;
        }
        Ok(Self {
            classes: classes.into_values().collect(),
            fields: fields.into_values().collect(),
            methods: methods.into_values().collect(),
            constructors: constructors.into_values().collect(),
        })
    }
    pub(crate) fn classes(&self) -> &[ClassKey] {
        &self.classes
    }
    pub(crate) fn fields(&self) -> &[FieldKey] {
        &self.fields
    }
    pub(crate) fn methods(&self) -> &[MemberKey] {
        &self.methods
    }
    pub(crate) fn constructors(&self) -> &[MemberKey] {
        &self.constructors
    }
    pub(crate) fn class_index(&self, key: &ClassKey) -> Result<usize, Frontier> {
        self.classes
            .iter()
            .position(|current| current == key)
            .ok_or_else(|| Frontier::new("jvm_metadata_binding", "exact Class key not requested"))
    }
    pub(crate) fn field_index(&self, key: &FieldKey) -> Result<usize, Frontier> {
        self.fields
            .iter()
            .position(|current| current == key)
            .ok_or_else(|| Frontier::new("jvm_metadata_binding", "exact field key not requested"))
    }
    pub(crate) fn method_index(&self, key: &MemberKey) -> Result<usize, Frontier> {
        key.validate_interface_receipt()?;
        self.methods
            .iter()
            .position(|current| current == key)
            .ok_or_else(|| Frontier::new("jvm_metadata_binding", "exact method key not requested"))
    }
    pub(crate) fn constructor_index(&self, key: &MemberKey) -> Result<usize, Frontier> {
        self.constructors
            .iter()
            .position(|current| current == key)
            .ok_or_else(|| {
                Frontier::new(
                    "jvm_metadata_binding",
                    "exact constructor key not requested",
                )
            })
    }
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct BoundBodyPlan<'a, 'body> {
    body: &'a BodyPlan<'body>,
    metadata: &'a MetadataPlan,
}
impl<'a, 'body> BoundBodyPlan<'a, 'body> {
    pub(crate) fn bind(
        body: &'a BodyPlan<'body>,
        metadata: &'a MetadataPlan,
    ) -> Result<Self, Frontier> {
        if !body.matches_current() {
            return Err(Frontier::new(
                "jvm_stale_body",
                "body changed before emission",
            ));
        }
        if let Some(frontier) = body.frontiers.first() {
            return Err(frontier.clone());
        }
        if let Some(bridge) = body.constructor_argument_conversion().and_then(CallArgumentConversion::bridge) {
            metadata.method_index(bridge)?;
        }
        for iteration in &body.iterations {
            for key in iteration.members() { metadata.method_index(key)?; }
        }
        for demand in &body.boolean_demands { metadata.method_index(&demand.member())?; }
        for entry in &body.expressions {
            if let Route::Planned(Operation::StringConcat(concat)) = &entry.route {
                for key in concat.members() {
                    if key.mode==InvocationMode::Constructor {metadata.constructor_index(key)?;}
                    else {metadata.method_index(key)?;}
                }
            }
            if let Route::Planned(Operation::Call(call) | Operation::New(call)) = &entry.route {
                for helper in call.reference_helpers() {
                    metadata.method_index(helper)?;
                }
                for conversion in call.conversions() {
                    if let Some(bridge) = conversion.bridge() {
                        metadata.method_index(bridge)?;
                    }
                }
                if let Some(component) = call.expanded().and_then(ExpandedArguments::component) {
                    metadata.class_index(component)?;
                }
            }
            match &entry.route {
                Route::Planned(Operation::FunctionalCreate {factory,..} | Operation::ReferenceCreate {factory,..}) => {
                    metadata.method_index(factory)?;
                    metadata.class_index(factory.owner())?;
                }
                Route::Planned(Operation::ReferenceCast { helper: Some(helper) } | Operation::InstanceOf { helper }) => {
                    metadata.method_index(helper)?;
                }
                Route::Planned(Operation::Call(call)) => {
                    metadata.method_index(call.member())?;
                }
                Route::Planned(Operation::New(call)) => {
                    metadata.constructor_index(call.member())?;
                }
                Route::Planned(Operation::SelectedField(selected)) => {
                    if selected.key().constant().is_none() || !selected.key().is_static() { metadata.class_index(selected.key().owner())?; }
                    if selected.key().constant.is_none() { metadata.field_index(selected.key())?; }
                }
                Route::Planned(Operation::Field(field)) if field.constant.is_none() => {
                    metadata.field_index(field)?;
                }
                _ => {}
            }
        }
        Ok(Self { body, metadata })
    }
    pub(crate) fn iteration(&self, statement:&Stmt) -> Result<&IterationPlan<'body>,Frontier> {
        self.body.iteration(statement)
    }
    pub(crate) fn body(&self) -> &'a BodyPlan<'body> {
        self.body
    }
    pub(crate) fn metadata(&self) -> &'a MetadataPlan {
        self.metadata
    }
}
#[cfg(test)]
#[path = "jvm_operation_plan_tests.rs"]
mod tests;

#[cfg(test)]
mod selected_field_namespace_contracts {
    use super::*;

    #[test]
    fn only_positive_type_or_package_receiver_roles_can_classify_namespaces() {
        use crate::original_java_authority::FieldReceiverRole::*;
        assert!(namespace_field_role(Type));
        assert!(namespace_field_role(Package));
        for role in [Value, Implicit, Super] {
            assert!(!namespace_field_role(role));
        }
    }

    #[test]
    fn legacy_own_volatile_field_lookup_cannot_bypass_selected_field_gate() {
        let fields = vec![(
            "flag".into(),
            "flag".into(),
            FieldKey {
                owner: ClassKey::platform("fixture.Owner", ""),
                name: "flag".into(),
                descriptor: "I".into(),
                is_static: false,
                is_final: false,
                is_volatile: true,
                original: None,
                constant: None,
            },
        )];
        assert_eq!(
            own_field(&fields, "flag").unwrap_err().code(),
            "jvm_volatile_field"
        );
        // The negative test grants no field from an absent spelling.
        assert!(own_field(&fields, "other").unwrap().is_none());
    }

    #[test]
    fn namespace_rewrite_is_limited_to_exact_receiver_subtree_pointers() {
        let receiver = Expr::FieldAccess(
            Box::new(Expr::Var("pkg".into(), Default::default())),
            "Owner".into(),
            Default::default(),
        );
        let field = Expr::FieldAccess(Box::new(receiver), "VALUE".into(), Default::default());
        let identical_other = Expr::FieldAccess(
            Box::new(Expr::Var("pkg".into(), Default::default())),
            "Owner".into(),
            Default::default(),
        );
        let Expr::FieldAccess(receiver, _, _) = &field else {
            unreachable!()
        };
        let mut expressions = Vec::new();
        collect_expression(&field, &mut expressions);
        collect_expression(&identical_other, &mut expressions);
        let mut entries = expressions
            .into_iter()
            .map(|expression| ExpressionPlan {
                expression,
                snapshot: expression.clone(),
                route: Route::Unsupported(Frontier::new("fixture", "unproved value")),
            })
            .collect::<Vec<_>>();
        mark_namespace_subtree(&mut entries, receiver);
        for entry in &entries {
            if std::ptr::eq(entry.expression, &field)
                || std::ptr::eq(entry.expression, &identical_other)
            {
                assert!(matches!(entry.route, Route::Unsupported(_)));
            }
            assert_eq!(entry.expression, &entry.snapshot);
        }
        assert_eq!(
            entries
                .iter()
                .filter(|entry| matches!(
                    entry.route,
                    Route::Planned(Operation::NamespaceQualifier)
                ))
                .count(),
            2
        );
        // An identical-looking separate receiver remains an unproved value.
        let Expr::FieldAccess(other_root, _, _) = &identical_other else {
            unreachable!()
        };
        assert!(
            entries
                .iter()
                .find(|entry| std::ptr::eq(entry.expression, other_root.as_ref()))
                .is_some_and(|entry| matches!(entry.route, Route::Unsupported(_)))
        );
    }
}

#[cfg(test)]
#[path = "jvm_literal_class_plan_tests.rs"]
mod literal_class_contracts;

#[cfg(test)]
#[path = "jvm_class_literal_provenance_tests.rs"]
mod class_literal_provenance_contracts;

#[cfg(test)]
#[path="jvm_field_array_component_tests.rs"]
mod field_array_component_tests;
