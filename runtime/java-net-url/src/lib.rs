//! Native URL(String) owner and parsing kernel for explicitly selected handlers.
//!
//! This component does not select Java process-global factories/providers and is
//! not yet admitted as a translator original-reference provider. In particular,
//! Object operations require explicit native resolver/text services; connection
//! operations and production provider admission remain unfinished.
mod ip;
mod object;
mod parser;
pub mod resolver;
pub use object::{Address, JarNullSite, ObjectError, Resolution, UrlServices};

use std::sync::Arc;
pub type Text = Vec<u16>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltinHandler {
    Http,
    Https,
    Ftp,
    File,
    Jar,
    Jrt,
    Jmod,
    Mailto,
}
impl BuiltinHandler {
    pub fn default_port(self) -> i32 {
        match self {
            Self::Http => 80,
            Self::Https => 443,
            Self::Ftp => 21,
            _ => -1,
        }
    }
}

/// Missing is an authoritative absence in the supplied handler world. An
/// incomplete catalogue must return Unproved, never invent unknown-protocol.
#[derive(Clone, Debug)]
pub enum HandlerSelection {
    Builtin(BuiltinHandler),
    Missing,
    Unproved,
    UntranslatedJava { binary_name: Text },
}
pub trait HandlerResolver {
    fn lookup(&self, protocol: &[u16]) -> HandlerSelection;
}

/// Closed, unmodified default handlers of the pinned Linux JDK19 observations.
/// Supplying this value is explicit; construction has no implicit default world.
/// A real integration must first establish its factory/provider/property state.
#[derive(Clone, Copy, Debug)]
pub struct ClosedBuiltinHandlers;
impl HandlerResolver for ClosedBuiltinHandlers {
    fn lookup(&self, protocol: &[u16]) -> HandlerSelection {
        use BuiltinHandler::*;
        for (name, handler) in [
            ("http", Http),
            ("https", Https),
            ("ftp", Ftp),
            ("file", File),
            ("jar", Jar),
            ("jrt", Jrt),
            ("jmod", Jmod),
            ("mailto", Mailto),
        ] {
            if eq_ascii(protocol, name) {
                return HandlerSelection::Builtin(handler);
            }
        }
        HandlerSelection::Missing
    }
}

/// IPAddressUtil's pinned startup property. This is separate from the Java
/// decimal-digit parser used for ports, which always accepts Character.digit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IpLiteralPolicy {
    #[default]
    Ascii,
    JavaCharacter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CauseKind {
    NullPointer,
    IllegalArgument,
    NumberFormat,
    Runtime,
}
impl CauseKind {
    pub fn class_name(self) -> &'static str {
        match self {
            Self::NullPointer => "java.lang.NullPointerException",
            Self::IllegalArgument => "java.lang.IllegalArgumentException",
            Self::NumberFormat => "java.lang.NumberFormatException",
            Self::Runtime => "java.lang.RuntimeException",
        }
    }
}
#[derive(Debug)]
pub struct Cause {
    kind: CauseKind,
    message: Text,
}
impl Cause {
    pub fn kind(&self) -> CauseKind {
        self.kind
    }
    pub fn message(&self) -> &[u16] {
        &self.message
    }
}
#[derive(Debug)]
pub struct MalformedUrl {
    message: Text,
    cause: Option<Arc<Cause>>,
}
impl MalformedUrl {
    pub fn message(&self) -> &[u16] {
        &self.message
    }
    pub fn cause(&self) -> Option<&Arc<Cause>> {
        self.cause.as_ref()
    }
}

/// Capability failures are not Java exceptions and must not be converted to
/// MalformedURLException or ClassNotFoundException by a caller adapter.
#[derive(Clone, Debug)]
pub enum UrlError {
    Malformed(Arc<MalformedUrl>),
    HandlerSelectionUnproved { protocol: Text },
    UntranslatedJavaHandler { protocol: Text, binary_name: Text },
}
impl UrlError {
    fn malformed(message: Text) -> Self {
        Self::Malformed(Arc::new(MalformedUrl {
            message,
            cause: None,
        }))
    }
    fn caused(kind: CauseKind, message: Text) -> Self {
        let cause = Arc::new(Cause {
            kind,
            message: message.clone(),
        });
        Self::Malformed(Arc::new(MalformedUrl {
            message,
            cause: Some(cause),
        }))
    }
}

/// Parser-produced String-reference provenance, not a JavaString transport grant.
/// A bridge must materialize one retained JavaString per node, use its existing
/// literal-empty header, and never merge private nodes merely by equal units.
#[derive(Clone, Debug)]
pub struct TextNode {
    units: Arc<Text>,
    empty_literal: bool,
}
impl TextNode {
    fn allocated(units: Text) -> Self {
        Self {
            units: Arc::new(units),
            empty_literal: false,
        }
    }
    fn empty_literal() -> Self {
        static EMPTY: std::sync::OnceLock<Arc<Text>> = std::sync::OnceLock::new();
        Self {
            units: EMPTY.get_or_init(|| Arc::new(Vec::new())).clone(),
            empty_literal: true,
        }
    }
    fn substring(units: &[u16]) -> Self {
        if units.is_empty() {
            Self::empty_literal()
        } else {
            Self::allocated(units.to_vec())
        }
    }
    fn slice(&self, start: usize, end: usize) -> Self {
        if start == 0 && end == self.units.len() {
            self.clone()
        } else {
            Self::substring(&self.units[start..end])
        }
    }
    pub fn units(&self) -> &[u16] {
        &self.units
    }
    pub fn same_node(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.units, &other.units)
    }
    pub fn is_empty_literal(&self) -> bool {
        self.empty_literal
    }
}
impl std::ops::Deref for TextNode {
    type Target = [u16];
    fn deref(&self) -> &[u16] {
        self.units()
    }
}
#[derive(Clone, Copy, Debug)]
pub enum StringField {
    Protocol,
    Authority,
    UserInfo,
    Host,
    Path,
    Query,
    Fragment,
    File,
}
#[derive(Debug)]
pub struct Parts {
    protocol: TextNode,
    handler: BuiltinHandler,
    authority: Option<TextNode>,
    user_info: Option<TextNode>,
    host: TextNode,
    port: i32,
    path: Option<TextNode>,
    query: Option<TextNode>,
    fragment: Option<TextNode>,
    file: Option<TextNode>,
}
impl Parts {
    pub fn stored_text(&self, field: StringField) -> Option<&TextNode> {
        match field {
            StringField::Protocol => Some(&self.protocol),
            StringField::Authority => self.authority.as_ref(),
            StringField::UserInfo => self.user_info.as_ref(),
            StringField::Host => Some(&self.host),
            StringField::Path => self.path.as_ref(),
            StringField::Query => self.query.as_ref(),
            StringField::Fragment => self.fragment.as_ref(),
            StringField::File => self.file.as_ref(),
        }
    }
    pub fn protocol(&self) -> &[u16] {
        self.protocol.units()
    }
    pub fn handler(&self) -> BuiltinHandler {
        self.handler
    }
    pub fn authority(&self) -> Option<&[u16]> {
        self.authority.as_deref()
    }
    pub fn user_info(&self) -> Option<&[u16]> {
        self.user_info.as_deref()
    }
    pub fn host(&self) -> &[u16] {
        self.host.units()
    }
    pub fn port(&self) -> i32 {
        self.port
    }
    pub fn default_port(&self) -> i32 {
        self.handler.default_port()
    }
    pub fn path(&self) -> Option<&[u16]> {
        self.path.as_deref()
    }
    pub fn query(&self) -> Option<&[u16]> {
        self.query.as_deref()
    }
    pub fn fragment(&self) -> Option<&[u16]> {
        self.fragment.as_deref()
    }
    pub fn file(&self) -> Option<&[u16]> {
        self.file.as_deref()
    }
    fn retain_file(&mut self) {
        self.file = match &self.query {
            None => self.path.clone(),
            Some(query) => {
                let mut units = self
                    .path
                    .as_ref()
                    .map(|p| p.units().to_vec())
                    .unwrap_or_else(|| text("null"));
                units.push(b'?' as u16);
                units.extend_from_slice(query.units());
                Some(TextNode::allocated(units))
            }
        };
    }
    pub fn external_form(&self) -> Text {
        let mut result = self.protocol.units().to_vec();
        result.push(b':' as u16);
        if let Some(authority) = &self.authority
            && !authority.is_empty()
        {
            result.extend(text("//"));
            result.extend_from_slice(authority.units());
        }
        if let Some(path) = &self.path {
            result.extend_from_slice(path.units());
        }
        if let Some(query) = &self.query {
            result.push(b'?' as u16);
            result.extend_from_slice(query.units());
        }
        if let Some(fragment) = &self.fragment {
            result.push(b'#' as u16);
            result.extend_from_slice(fragment.units());
        }
        result
    }
    /// Each call models the fresh String result; it does not reuse a field node.
    pub fn external_form_text(&self) -> TextNode {
        TextNode::allocated(self.external_form())
    }
}

/// Clone retains the allocation, while every successful construction is fresh.
/// There is deliberately no Default, payload Eq or Hash. Java operations require
/// explicit native services; payload equality must never stand in for URL.equals.
///
/// ```compile_fail
/// let counterfeit = java_net_url_runtime::JavaUrl::default();
/// ```
/// ```compile_fail
/// fn value_contract<T: Eq + std::hash::Hash>() {}
/// value_contract::<java_net_url_runtime::JavaUrl>();
/// ```
#[derive(Clone, Debug)]
pub struct JavaUrl {
    state: Arc<object::Owner>,
}
impl JavaUrl {
    pub fn construct(
        spec: Option<&[u16]>,
        handlers: &impl HandlerResolver,
        ip_policy: IpLiteralPolicy,
    ) -> Result<Self, UrlError> {
        let parts = parser::parse(spec, handlers, ip_policy)?;
        Ok(Self {
            state: Arc::new(object::Owner::new(parts)),
        })
    }
    pub fn parts(&self) -> &Parts {
        &self.state.parts
    }
    pub fn same_reference(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.state, &other.state)
    }
    /// Nonretaining allocation token. Keep an owner alive while using it for
    /// comparisons or caches; an address alone does not retain Java identity.
    pub fn reference_identity(&self) -> *const () {
        Arc::as_ptr(&self.state).cast()
    }
}

fn text(s: &str) -> Text {
    s.encode_utf16().collect()
}
fn eq_ascii(units: &[u16], s: &str) -> bool {
    units.iter().copied().eq(s.bytes().map(u16::from))
}
fn starts_ascii_ignore_case(units: &[u16], s: &str) -> bool {
    units.len() >= s.len()
        && units
            .iter()
            .take(s.len())
            .zip(s.bytes())
            .all(|(&u, b)| u == u16::from(b) || (u <= 127 && (u as u8).eq_ignore_ascii_case(&b)))
}
static CHARACTERS: &[u8] = include_bytes!("../data/jdk19-url-characters.bin");
const _: () = {
    assert!(CHARACTERS.len() == 8 + 65536 * 2);
    let magic = *b"JURLCH02";
    let mut i = 0;
    while i < magic.len() {
        assert!(CHARACTERS[i] == magic[i]);
        i += 1;
    }
};
fn flags(unit: u16) -> u8 {
    CHARACTERS[8 + usize::from(unit) * 2]
}
fn decimal(unit: u16) -> Option<u8> {
    (flags(unit) & 15).checked_sub(1)
}
fn hex_digit(unit: u16, policy: IpLiteralPolicy) -> Option<u8> {
    match policy {
        IpLiteralPolicy::JavaCharacter => CHARACTERS[9 + usize::from(unit) * 2].checked_sub(1),
        IpLiteralPolicy::Ascii => match unit {
            0x30..=0x39 => Some((unit - 0x30) as u8),
            0x41..=0x46 => Some((unit - 0x41 + 10) as u8),
            0x61..=0x66 => Some((unit - 0x61 + 10) as u8),
            _ => None,
        },
    }
}
