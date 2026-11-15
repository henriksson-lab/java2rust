// Foundation only: registration requires a compiler-owned original-header proof.
// No missing metadata is interpreted as Java nonmembership. N is the selected
// Number view (normally JavaLocalNumber), not the source generic payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JavaNumberProjectionUnknown {
    Unregistered,
    ConflictingDescriptor,
    ConflictingFacet,
    WrongHeader,
    WrongView,
}

pub enum JavaNumberProjection<N> {
    Unknown(JavaNumberProjectionUnknown),
    CertifiedNonNumber,
    Number(N),
}
impl<N> JavaNumberProjection<N> {
    pub fn type_test(&self) -> Option<bool> {
        match self {
            Self::Unknown(_) => None,
            Self::CertifiedNonNumber => Some(false),
            Self::Number(_) => Some(true),
        }
    }
}

// The local and synchronized closures retain only the original header/view
// belonging to this value. They never enter the global type registry.
pub enum JavaLocalNumberProjection<N> {
    Unknown(JavaNumberProjectionUnknown),
    CertifiedNonNumber {
        proof: &'static str,
    },
    Factory {
        proof: &'static str,
        factory: std::rc::Rc<dyn std::ops::Fn() -> JavaNumberProjection<N>>,
    },
    Synchronized(JavaSyncNumberProjection<N>),
}
pub enum JavaSyncNumberProjection<N> {
    Unknown(JavaNumberProjectionUnknown),
    CertifiedNonNumber {
        proof: &'static str,
    },
    Factory {
        proof: &'static str,
        factory: std::sync::Arc<
            dyn std::ops::Fn() -> JavaNumberProjection<N> + ::std::marker::Send + ::std::marker::Sync,
        >,
    },
}
impl<N> Clone for JavaLocalNumberProjection<N> {
    fn clone(&self) -> Self {
        match self {
            Self::Unknown(reason) => Self::Unknown(*reason),
            Self::CertifiedNonNumber { proof } => Self::CertifiedNonNumber { proof },
            Self::Factory { proof, factory } => Self::Factory {
                proof,
                factory: factory.clone(),
            },
            Self::Synchronized(value) => Self::Synchronized(value.clone()),
        }
    }
}
impl<N> Clone for JavaSyncNumberProjection<N> {
    fn clone(&self) -> Self {
        match self {
            Self::Unknown(reason) => Self::Unknown(*reason),
            Self::CertifiedNonNumber { proof } => Self::CertifiedNonNumber { proof },
            Self::Factory { proof, factory } => Self::Factory {
                proof,
                factory: factory.clone(),
            },
        }
    }
}
impl<N> Default for JavaLocalNumberProjection<N> {
    fn default() -> Self {
        Self::Unknown(JavaNumberProjectionUnknown::Unregistered)
    }
}
impl<N> Default for JavaSyncNumberProjection<N> {
    fn default() -> Self {
        Self::Unknown(JavaNumberProjectionUnknown::Unregistered)
    }
}
impl<N> JavaLocalNumberProjection<N> {
    pub fn from_factory<F: std::ops::Fn() -> JavaNumberProjection<N> + 'static>(
        proof: &'static str,
        factory: F,
    ) -> Self {
        Self::Factory {
            proof,
            factory: std::rc::Rc::new(factory),
        }
    }
    pub fn certified_non_number(proof: &'static str) -> Self {
        Self::CertifiedNonNumber { proof }
    }
    pub fn project(&self) -> JavaNumberProjection<N> {
        match self {
            Self::Unknown(reason) => JavaNumberProjection::Unknown(*reason),
            Self::CertifiedNonNumber { .. } => JavaNumberProjection::CertifiedNonNumber,
            Self::Factory { factory, .. } => factory(),
            Self::Synchronized(value) => value.project(),
        }
    }
    fn same_receipt(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Unknown(a), Self::Unknown(b)) => a == b,
            (Self::CertifiedNonNumber { proof: a }, Self::CertifiedNonNumber { proof: b }) => {
                a == b
            }
            (
                Self::Factory {
                    proof: a,
                    factory: x,
                },
                Self::Factory {
                    proof: b,
                    factory: y,
                },
            ) => a == b && std::rc::Rc::ptr_eq(x, y),
            (Self::Synchronized(a), Self::Synchronized(b)) => a.same_receipt(b),
            _ => false,
        }
    }
}
impl<N> JavaSyncNumberProjection<N> {
    pub fn from_factory<F>(proof: &'static str, factory: F) -> Self
    where
        F: std::ops::Fn() -> JavaNumberProjection<N> + ::std::marker::Send + ::std::marker::Sync + 'static,
    {
        Self::Factory {
            proof,
            factory: std::sync::Arc::new(factory),
        }
    }
    pub fn certified_non_number(proof: &'static str) -> Self {
        Self::CertifiedNonNumber { proof }
    }
    pub fn project(&self) -> JavaNumberProjection<N> {
        match self {
            Self::Unknown(reason) => JavaNumberProjection::Unknown(*reason),
            Self::CertifiedNonNumber { .. } => JavaNumberProjection::CertifiedNonNumber,
            Self::Factory { factory, .. } => factory(),
        }
    }
    fn same_receipt(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Unknown(a), Self::Unknown(b)) => a == b,
            (Self::CertifiedNonNumber { proof: a }, Self::CertifiedNonNumber { proof: b }) => {
                a == b
            }
            (
                Self::Factory {
                    proof: a,
                    factory: x,
                },
                Self::Factory {
                    proof: b,
                    factory: y,
                },
            ) => a == b && std::sync::Arc::ptr_eq(x, y),
            _ => false,
        }
    }
}

// Canonical interface-projection maps already travel with erased headers.
// Dedicated methods add tri-state evidence; ordinary positive interface lookup
// remains unchanged. A duplicate incompatible facet becomes Unknown permanently.
impl JavaSyncSourceInterfaceProjections {
    pub fn number_projection<N: std::any::Any>(&self) -> JavaLocalNumberProjection<N> {
        self.project::<JavaLocalNumberProjection<N>>()
            .unwrap_or_default()
    }
    pub fn with_number_projection<N: std::any::Any>(
        mut self,
        facet: JavaSyncNumberProjection<N>,
    ) -> Self {
        let value = JavaLocalNumberProjection::Synchronized(facet.clone());
        if let Some(old) = self.project::<JavaLocalNumberProjection<N>>() {
            if old.same_receipt(&value) {
                return self;
            }
            let conflict = JavaSyncNumberProjection::<N>::Unknown(
                JavaNumberProjectionUnknown::ConflictingFacet,
            );
            return self.replace_number_projection(conflict);
        }
        self = self.replace_number_projection(facet);
        self
    }
    fn replace_number_projection<N: std::any::Any>(
        mut self,
        facet: JavaSyncNumberProjection<N>,
    ) -> Self {
        let factory: std::sync::Arc<
            dyn std::ops::Fn() -> Box<dyn std::any::Any> + ::std::marker::Send + ::std::marker::Sync,
        > = std::sync::Arc::new(move || {
            Box::new(JavaLocalNumberProjection::Synchronized(facet.clone()))
        });
        std::sync::Arc::make_mut(&mut self.factories).insert(
            std::any::TypeId::of::<JavaLocalNumberProjection<N>>(),
            factory,
        );
        self
    }
}
impl JavaSourceInterfaceProjections {
    pub fn number_projection<N: std::any::Any>(&self) -> JavaLocalNumberProjection<N> {
        self.project::<JavaLocalNumberProjection<N>>()
            .unwrap_or_default()
    }
    pub fn with_number_projection<N: std::any::Any>(
        mut self,
        facet: JavaLocalNumberProjection<N>,
    ) -> Self {
        let facet = match self.project::<JavaLocalNumberProjection<N>>() {
            Some(old) if old.same_receipt(&facet) => return self,
            Some(_) => {
                JavaLocalNumberProjection::Unknown(JavaNumberProjectionUnknown::ConflictingFacet)
            }
            None => facet,
        };
        let factory: std::rc::Rc<dyn std::ops::Fn() -> Box<dyn std::any::Any>> =
            std::rc::Rc::new(move || Box::new(facet.clone()));
        std::rc::Rc::make_mut(&mut self.local).insert(
            std::any::TypeId::of::<JavaLocalNumberProjection<N>>(),
            factory,
        );
        self
    }
    pub fn with_synchronized_number_projection<N: std::any::Any>(
        mut self,
        facet: JavaSyncNumberProjection<N>,
    ) -> Self {
        if let Some(old) = self.project::<JavaLocalNumberProjection<N>>() {
            if old.same_receipt(&JavaLocalNumberProjection::Synchronized(facet.clone())) {
                return self;
            }
            return self.with_number_projection(JavaLocalNumberProjection::<N>::Unknown(
                JavaNumberProjectionUnknown::ConflictingFacet,
            ));
        }
        self.synchronized = self.synchronized.with_number_projection(facet);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JavaNumberHeaderDomain {
    Local,
    Synchronized,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JavaNumberDescriptorConflict;
type JavaNumberErasedProjector = dyn std::ops::Fn(&dyn std::any::Any) -> JavaNumberProjection<Box<dyn std::any::Any>>
    + ::std::marker::Send
    + ::std::marker::Sync;
#[derive(Clone)]
enum JavaNumberHeaderRegistration {
    Ready {
        proof: &'static str,
        domain: JavaNumberHeaderDomain,
        project: std::sync::Arc<JavaNumberErasedProjector>,
    },
    Conflict,
}
fn java_number_header_registry() -> &'static std::sync::Mutex<
    std::collections::HashMap<(std::any::TypeId, std::any::TypeId), JavaNumberHeaderRegistration>,
> {
    static REGISTRY: std::sync::OnceLock<
        std::sync::Mutex<
            std::collections::HashMap<
                (std::any::TypeId, std::any::TypeId),
                JavaNumberHeaderRegistration,
            >,
        >,
    > = std::sync::OnceLock::new();
    REGISTRY.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
fn java_register_number_header_descriptor_inner<H: std::any::Any, N: std::any::Any>(
    proof: &'static str,
    domain: JavaNumberHeaderDomain,
    factory: fn(&H) -> JavaNumberProjection<N>,
) -> Result<(), JavaNumberDescriptorConflict> {
    let key = (std::any::TypeId::of::<H>(), std::any::TypeId::of::<N>());
    let mut registry = java_number_header_registry()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some(old) = registry.get(&key) {
        if matches!(old, JavaNumberHeaderRegistration::Ready { proof: old_proof, domain: old_domain, .. }
            if *old_proof == proof && *old_domain == domain)
        {
            return Ok(());
        }
        registry.insert(key, JavaNumberHeaderRegistration::Conflict);
        return Err(JavaNumberDescriptorConflict);
    }
    // This closure captures ONLY a function pointer. Neither H nor N instances
    // are retained, and neither needs Send/Sync/Clone at this generic boundary.
    let project = std::sync::Arc::new(move |value: &dyn std::any::Any| {
        let Some(header) = value.downcast_ref::<H>() else {
            return JavaNumberProjection::Unknown(JavaNumberProjectionUnknown::WrongHeader);
        };
        match factory(header) {
            JavaNumberProjection::Unknown(reason) => JavaNumberProjection::Unknown(reason),
            JavaNumberProjection::CertifiedNonNumber => JavaNumberProjection::CertifiedNonNumber,
            JavaNumberProjection::Number(number) => {
                JavaNumberProjection::Number(Box::new(number) as Box<dyn std::any::Any>)
            }
        }
    });
    registry.insert(
        key,
        JavaNumberHeaderRegistration::Ready {
            proof,
            domain,
            project,
        },
    );
    Ok(())
}
/// `proof` is a stable compiler descriptor fingerprint: original declaration,
/// backend, exact H/N and canonical adapter recipe/version/ABI. Identical fingerprints
/// promise the same recipe, including across codegen units; a changed recipe
/// must have a different fingerprint. Function addresses are not stable identity.
/// As with certified negative facets, this API trusts the compiler certificate.
pub fn java_register_number_header_descriptor<H: std::any::Any, N: std::any::Any>(
    proof: &'static str,
    factory: fn(&H) -> JavaNumberProjection<N>,
) -> Result<(), JavaNumberDescriptorConflict> {
    java_register_number_header_descriptor_inner(proof, JavaNumberHeaderDomain::Local, factory)
}
pub fn java_register_sync_number_header_descriptor<
    H: std::any::Any + ::std::marker::Send + ::std::marker::Sync,
    N: std::any::Any,
>(
    proof: &'static str,
    factory: fn(&H) -> JavaNumberProjection<N>,
) -> Result<(), JavaNumberDescriptorConflict> {
    java_register_number_header_descriptor_inner(
        proof,
        JavaNumberHeaderDomain::Synchronized,
        factory,
    )
}
pub fn java_number_header_projection<N: std::any::Any>(
    value: &dyn std::any::Any,
) -> JavaNumberProjection<N> {
    let entry = {
        let registry = java_number_header_registry()
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        registry
            .get(&(value.type_id(), std::any::TypeId::of::<N>()))
            .cloned()
    }; // Release lock before creating views or entering user virtual operations.
    let Some(entry) = entry else {
        return JavaNumberProjection::Unknown(JavaNumberProjectionUnknown::Unregistered);
    };
    let JavaNumberHeaderRegistration::Ready { project, .. } = entry else {
        return JavaNumberProjection::Unknown(JavaNumberProjectionUnknown::ConflictingDescriptor);
    };
    match project(value) {
        JavaNumberProjection::Unknown(reason) => JavaNumberProjection::Unknown(reason),
        JavaNumberProjection::CertifiedNonNumber => JavaNumberProjection::CertifiedNonNumber,
        JavaNumberProjection::Number(number) => match number.downcast::<N>() {
            Ok(number) => JavaNumberProjection::Number(*number),
            Err(_) => JavaNumberProjection::Unknown(JavaNumberProjectionUnknown::WrongView),
        },
    }
}
pub fn java_nullable_number_header_projection<N: std::any::Any>(
    value: Option<&dyn std::any::Any>,
) -> Option<JavaNumberProjection<N>> {
    value.map(java_number_header_projection::<N>)
}

impl JavaErasedValue {
    pub fn with_number_projection<N: std::any::Any>(
        mut self,
        facet: JavaLocalNumberProjection<N>,
    ) -> Self {
        self.source_interfaces = self.source_interfaces.with_number_projection(facet);
        self
    }
    pub fn with_synchronized_number_projection<N: std::any::Any>(
        mut self,
        facet: JavaSyncNumberProjection<N>,
    ) -> Self {
        self.source_interfaces = self
            .source_interfaces
            .with_synchronized_number_projection(facet);
        self
    }
}
impl JavaSyncErasedReference {
    pub fn with_number_projection<N: std::any::Any>(
        mut self,
        facet: JavaSyncNumberProjection<N>,
    ) -> Self {
        self.source_interfaces = self.source_interfaces.with_number_projection(facet);
        self
    }
}

// Capability query only: it does not implement Java casts or convert Unknown
// into an exception. Complete per-value facets have priority over type recipes.
pub fn java_managed_number_projection<N: std::any::Any>(
    mut value: &dyn std::any::Any,
) -> JavaNumberProjection<N> {
    loop {
        let facet = if let Some(header) = value.downcast_ref::<JavaErasedValue>() {
            Some((
                header.source_interfaces.number_projection::<N>(),
                header.as_any(),
            ))
        } else if let Some(header) = value.downcast_ref::<JavaSyncErasedReference>() {
            Some((
                header.source_interfaces.number_projection::<N>(),
                header.as_any(),
            ))
        } else {
            None
        };
        if let Some((facet, original)) = facet {
            match facet {
                JavaLocalNumberProjection::Unknown(JavaNumberProjectionUnknown::Unregistered) => {
                    value = original;
                    continue;
                }
                complete => return complete.project(),
            }
        }
        if let Some(inner) = java_erased_reference_transport_inner(value) {
            value = inner;
            continue;
        }
        return java_number_header_projection(value);
    }
}
pub fn java_nullable_managed_number_projection<N: std::any::Any>(
    value: Option<&dyn std::any::Any>,
) -> Option<JavaNumberProjection<N>> {
    value.map(java_managed_number_projection::<N>)
}
