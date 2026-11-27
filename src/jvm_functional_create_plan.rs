//! Mechanical factory selection from a genuine functional observation and the
//! SAME expected-definition catalog. This never selects by SAM or class name.
use super::*;
fn fail(detail: impl Into<String>) -> Frontier {
    Frontier::new("jvm_functional_factory", detail)
}
pub(super) fn plan(input: &BodyInput<'_>, expression: &Expr) -> Result<Operation, Frontier> {
    let Expr::Lambda { origin, .. } = expression else {
        return Err(fail("factory requires original lambda"));
    };
    if input.provenance.is_none() {
        return Err(fail("factory requires canonical prepared body"));
    }
    let site = origin
        .original_site()
        .ok_or_else(|| fail("synthetic lambda has no functional site"))?;
    let selected = if let Some(queries) = input.queries {
        queries.functional_selection(input.unit, input.context, site)?
    } else {
        input
            .environment
            .functional_selection(input.unit, input.context, site)?
    }
    .ok_or_else(|| fail("missing original functional selection"))?;
    if selected.original_site() != site
        || selected.context() != input.context
        || selected.source() != input.unit
        || !selected.is_supported_static_body()
        || selected.caller_binary_owner()
            != input
                .owner
                .source_names
                .as_ref()
                .ok_or_else(|| fail("missing lexical source owner"))?
                .binary
    {
        return Err(fail(
            "functional observation differs from actual lexical scope",
        ));
    }
    let catalog = &input.census.functional_helpers;
    catalog.validate_environment(input.environment)?;
    let key = catalog
        .method_for_selection(&selected)
        .ok_or_else(|| fail("functional site has no executable mechanical factory"))?;
    if key.site() != site {
        return Err(fail("factory key has another functional site"));
    }
    catalog.validate_member(key.owner(), key.name(), key.descriptor())?;
    let descriptor = classfile::method_descriptor(key.descriptor())?;
    if !descriptor.parameters().is_empty()
        || !matches!(descriptor.result(), ValueType::Reference(_))
        || descriptor.result().descriptor() != selected.target_descriptor()
    {
        return Err(fail("first static factory has incompatible descriptor"));
    }
    let factory = MemberKey {
        owner: ClassKey::functional_only(key.owner()),
        name: key.name().into(),
        descriptor: key.descriptor().into(),
        mode: InvocationMode::Static,
        source_declaration: None,
        public_interface: None,
                source_reference: None,
    };
    let target_type = functional_reference_type(input, &selected, selected.target_graph())?;
    if !compatible_java(descriptor.result(), &target_type) {
        return Err(fail("factory lost original target reference type"));
    }
    Ok(Operation::FunctionalCreate {
        factory,
        target_type,
        site: site.clone(),
        body_operation: key.body_operation(),
    })
}
