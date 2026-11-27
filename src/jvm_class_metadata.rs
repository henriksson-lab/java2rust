//! Read-only JVM header census for compiler-owned expected scaffold bytes.
//! This parser mints no definition, SOURCE body, access or execution receipt.
//! It checks consumed headers/descriptors; it is not a bytecode/unused-CP verifier.
use crate::java_ir::PrimitiveType;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ValueType {
    Void,
    Primitive(PrimitiveType),
    Reference(String),
}
impl ValueType {
    pub(crate) fn descriptor(&self) -> String {
        match self {
            Self::Void => "V".into(),
            Self::Reference(value) => value.clone(),
            Self::Primitive(value) => match value {
                PrimitiveType::Boolean => "Z",
                PrimitiveType::Byte => "B",
                PrimitiveType::Short => "S",
                PrimitiveType::Char => "C",
                PrimitiveType::Int => "I",
                PrimitiveType::Long => "J",
                PrimitiveType::Float => "F",
                PrimitiveType::Double => "D",
            }
            .into(),
        }
    }
    pub(crate) fn supported(&self) -> bool {
        matches!(
            self,
            Self::Void
                | Self::Primitive(
                    PrimitiveType::Int | PrimitiveType::Boolean | PrimitiveType::Char
                )
                | Self::Reference(_)
        )
    }
    /// Checked method transport is wider than fields, arrays and callback ABIs.
    pub(crate) fn method_supported(&self) -> bool {
        self.supported() || matches!(self, Self::Primitive(PrimitiveType::Double))
    }
    pub(crate) fn is_reference(&self) -> bool {
        matches!(self, Self::Reference(_))
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MethodDescriptor {
    parameters: Vec<ValueType>,
    result: ValueType,
}
impl MethodDescriptor {
    pub(crate) fn parameters(&self) -> &[ValueType] {
        &self.parameters
    }
    pub(crate) fn result(&self) -> &ValueType {
        &self.result
    }
}
fn descriptor_type(bytes: &[u8], at: &mut usize, allow_void: bool) -> Result<ValueType, String> {
    let start = *at;
    let code = *bytes.get(*at).ok_or("truncated JVM descriptor")?;
    *at += 1;
    let primitive = match code {
        b'Z' => Some(PrimitiveType::Boolean),
        b'B' => Some(PrimitiveType::Byte),
        b'S' => Some(PrimitiveType::Short),
        b'C' => Some(PrimitiveType::Char),
        b'I' => Some(PrimitiveType::Int),
        b'J' => Some(PrimitiveType::Long),
        b'F' => Some(PrimitiveType::Float),
        b'D' => Some(PrimitiveType::Double),
        _ => None,
    };
    if let Some(primitive) = primitive {
        return Ok(ValueType::Primitive(primitive));
    }
    match code {
        b'V' if allow_void => Ok(ValueType::Void),
        b'[' => {
            let mut dimensions = 1;
            while bytes.get(*at) == Some(&b'[') {
                dimensions += 1;
                *at += 1;
            }
            if dimensions > 255 {
                return Err("JVM array descriptor exceeds255dimensions".into());
            }
            descriptor_type(bytes, at, false)?;
            Ok(ValueType::Reference(
                std::str::from_utf8(&bytes[start..*at])
                    .map_err(|e| e.to_string())?
                    .into(),
            ))
        }
        b'L' => {
            let name_start = *at;
            while bytes.get(*at).is_some_and(|b| *b != b';') {
                if bytes[*at].is_ascii_whitespace()
                    || matches!(bytes[*at], b'.' | b'[' | b'(' | b')' | b'<' | b'>')
                {
                    return Err("invalid JVM reference descriptor".into());
                }
                *at += 1;
            }
            if *at == name_start || bytes.get(*at) != Some(&b';') {
                return Err("unterminated JVM reference descriptor".into());
            }
            let name = std::str::from_utf8(&bytes[name_start..*at]).map_err(|e| e.to_string())?;
            if name.split('/').any(str::is_empty) {
                return Err("empty JVM internal name component".into());
            }
            *at += 1;
            let descriptor = std::str::from_utf8(&bytes[start..*at]).map_err(|e| e.to_string())?;
            Ok(ValueType::Reference(descriptor.into()))
        }
        _ => Err("invalid JVM descriptor kind".into()),
    }
}
pub(crate) fn field_descriptor(text: &str) -> Result<ValueType, String> {
    let mut at = 0;
    let result = descriptor_type(text.as_bytes(), &mut at, false)?;
    if at != text.len() {
        return Err("trailing JVM field descriptor bytes".into());
    }
    Ok(result)
}
pub(crate) fn method_descriptor(text: &str) -> Result<MethodDescriptor, String> {
    let bytes = text.as_bytes();
    if bytes.first() != Some(&b'(') {
        return Err("JVM method descriptor lacks opening parenthesis".into());
    }
    let mut at = 1;
    let mut parameters = vec![];
    while bytes.get(at) != Some(&b')') {
        parameters.push(descriptor_type(bytes, &mut at, false)?);
    }
    at += 1;
    let result = descriptor_type(bytes, &mut at, true)?;
    if at != bytes.len() {
        return Err("trailing JVM method descriptor bytes".into());
    }
    Ok(MethodDescriptor { parameters, result })
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ConstantValue {
    Integer(i32),
    Long(i64),
    FloatBits(u32),
    DoubleBits(u64),
    String(Vec<u16>),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FieldHeader {
    name: String,
    descriptor: String,
    flags: u16,
    constant: Option<ConstantValue>,
}
impl FieldHeader {
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn flags(&self) -> u16 {
        self.flags
    }
    pub(crate) fn constant(&self) -> Option<&ConstantValue> {
        self.constant.as_ref()
    }
    pub(crate) fn is_static(&self) -> bool {
        self.flags & 0x0008 != 0
    }
    pub(crate) fn is_final(&self) -> bool {
        self.flags & 0x0010 != 0
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MethodHeader {
    name: String,
    descriptor: String,
    flags: u16,
    code: Option<MethodCode>,
}
impl MethodHeader {
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn flags(&self) -> u16 {
        self.flags
    }
    pub(crate) fn code(&self) -> Option<&MethodCode> {
        self.code.as_ref()
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MethodCode {
    bytes: Vec<u8>,
    max_stack: u16,
    max_locals: u16,
    exception_handlers: u16,
}
impl MethodCode {
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClassHeader {
    binary_name: String,
    flags: u16,
    superclass: Option<String>,
    interfaces: Vec<String>,
    fields: Vec<FieldHeader>,
    methods: Vec<MethodHeader>,
    nest_host: Option<String>,
    nest_members: Vec<String>,
    pool: Vec<Pool>,
    structural_nesting: bool,
    own_nesting: bool,
    major_version: u16,
    bootstrap_methods: Vec<BootstrapEntry>,
}
impl ClassHeader {
    /// Exact compiler-owned original-lookup recipe. This does not license
    /// calling other private methods in this Source definition.
    pub(crate) fn validate_original_lookup(&self, name: &str) -> Result<(), String> {
        let mut matching = self.methods.iter().filter(|m| m.name == name);
        let method = matching.next().ok_or("compiler Source lookup member missing")?;
        if matching.next().is_some()
            || method.flags != 0x000a
            || method.descriptor != crate::jvm_source_members::LOOKUP_DESCRIPTOR {
            return Err("compiler Source lookup flags/ABI differ".into());
        }
        let code = method.code.as_ref().ok_or("compiler Source lookup Code missing")?;
        if code.max_stack != 1 || code.max_locals != 0 || code.exception_handlers != 0
            || code.bytes.len() != 4 || code.bytes[0] != 0xb8 || code.bytes[3] != 0xb0 {
            return Err("compiler Source lookup is not the exact original-lookup recipe".into());
        }
        let index = u16::from_be_bytes([code.bytes[1], code.bytes[2]]);
        let (tag, owner, target, descriptor) = pool_member(&self.pool, index)?;
        if tag != 10 || owner != "java.lang.invoke.MethodHandles" || target != "lookup"
            || descriptor != crate::jvm_source_members::LOOKUP_DESCRIPTOR {
            return Err("compiler Source lookup target differs".into());
        }
        Ok(())
    }
    pub(crate) fn binary_name(&self) -> &str {
        &self.binary_name
    }
    pub(crate) fn flags(&self) -> u16 {
        self.flags
    }
    pub(crate) fn nest_host(&self) -> Option<&str> {
        self.nest_host.as_deref()
    }
    pub(crate) fn nest_members(&self) -> &[String] {
        &self.nest_members
    }
    pub(crate) fn super_binary(&self) -> Option<&str> {
        self.superclass.as_deref()
    }
    pub(crate) fn interface_binaries(&self) -> &[String] {
        &self.interfaces
    }
    pub(crate) fn superclass(&self) -> Option<&str> {
        self.superclass.as_deref()
    }
    pub(crate) fn interfaces(&self) -> &[String] {
        &self.interfaces
    }
    pub(crate) fn fields(&self) -> &[FieldHeader] {
        &self.fields
    }
    pub(crate) fn methods(&self) -> &[MethodHeader] {
        &self.methods
    }
    /// Authenticate a deliberately tiny mechanical definition, not arbitrary
    /// SOURCE algorithms or unchecked constant-pool contents.
    pub(crate) fn validate_cast_helper(
        &self,
        binary: &str,
        methods: &std::collections::BTreeMap<String, String>,
    ) -> Result<(), String> {
        let typed = methods
            .iter()
            .map(|(name, target)| {
                (
                    name.clone(),
                    (
                        crate::jvm_cast_helpers::HelperOperation::CheckCast,
                        target.clone(),
                    ),
                )
            })
            .collect();
        self.validate_type_helper(binary, &typed)
    }
    pub(crate) fn validate_type_helper(
        &self,
        binary: &str,
        methods: &std::collections::BTreeMap<
            String,
            (crate::jvm_cast_helpers::HelperOperation, String),
        >,
    ) -> Result<(), String> {
        if self.binary_name != binary
            || self.flags != 0x0031
            || self.superclass.as_deref() != Some("java.lang.Object")
            || !self.interfaces.is_empty()
            || !self.fields.is_empty()
            || self.structural_nesting
            || self.nest_host.is_some()
            || !self.nest_members.is_empty()
            || methods.is_empty()
            || self.methods.len() != methods.len() + 1
        {
            return Err("cast helper is not an empty standalone final Object subclass".into());
        }
        let mut constructor = false;
        let mut observed = std::collections::BTreeSet::new();
        for method in &self.methods {
            let code = method
                .code
                .as_ref()
                .ok_or("cast helper method has no Code")?;
            if code.max_stack != 1 || code.max_locals != 1 || code.exception_handlers != 0 {
                return Err("cast helper method stack/locals/handlers differ".into());
            }
            if method.name == "<init>" {
                if constructor
                    || method.flags != 0x0002
                    || method.descriptor != "()V"
                    || code.bytes.len() != 5
                    || code.bytes[0] != 0x2a
                    || code.bytes[1] != 0xb7
                    || code.bytes[4] != 0xb1
                {
                    return Err("cast helper constructor is not trivial/private".into());
                }
                let index = u16::from_be_bytes([code.bytes[2], code.bytes[3]]);
                let (tag, owner, name, descriptor) = pool_member(&self.pool, index)?;
                if tag != 10
                    || owner != "java.lang.Object"
                    || name != "<init>"
                    || descriptor != "()V"
                {
                    return Err("cast helper constructor does not invoke Object constructor".into());
                }
                constructor = true;
            } else {
                if !observed.insert(method.name.as_str()) {
                    return Err("duplicate mechanical type helper method".into());
                }
                let (operation, target) = methods
                    .get(&method.name)
                    .ok_or("unregistered type helper method")?;
                if method.flags != 0x0009 || method.descriptor != operation.descriptor() {
                    return Err("type helper flags/ABI differ from its exact operation".into());
                }
                // javac removes a cast to Object from an Object operand. The
                // authenticated target still belongs to the original receipt;
                // only this exact identity body is equivalent to that cast.
                if *operation == crate::jvm_cast_helpers::HelperOperation::CheckCast
                    && target == "Ljava/lang/Object;"
                    && code.bytes == [0x2a, 0xb0]
                {
                    continue;
                }
                if code.bytes.len() != 5
                    || code.bytes[0] != 0x2a
                    || code.bytes[1] != operation.opcode()
                    || code.bytes[4] != operation.return_opcode()
                {
                    return Err(
                        "type helper opcode/return/ABI differs from its exact operation".into(),
                    );
                }
                let index = u16::from_be_bytes([code.bytes[2], code.bytes[3]]);
                if reference_class_descriptor(&self.pool, index)? != *target {
                    return Err("type helper Class operand differs from original receipt".into());
                }
            }
        }
        if !constructor {
            return Err("cast helper has no authenticated constructor".into());
        }
        Ok(())
    }
    pub(crate) fn field(&self, name: &str) -> Result<&FieldHeader, String> {
        let mut rows = self.fields.iter().filter(|field| field.name == name);
        let row = rows
            .next()
            .ok_or("expected classfile has no original field")?;
        if rows.next().is_some() {
            return Err("ambiguous classfile field name".into());
        }
        Ok(row)
    }
}
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        let end = self
            .at
            .checked_add(count)
            .ok_or("classfile length overflow")?;
        let bytes = self.bytes.get(self.at..end).ok_or("truncated classfile")?;
        self.at = end;
        Ok(bytes)
    }
    fn u1(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u2(&mut self) -> Result<u16, String> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u4(&mut self) -> Result<u32, String> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pool {
    Empty,
    Utf16(Vec<u16>),
    Class(u16),
    String(u16),
    Integer(i32),
    Long(i64),
    Float(u32),
    Double(u64),
    Member {
        tag: u8,
        owner: u16,
        name_type: u16,
    },
    NameType {
        name: u16,
        descriptor: u16,
    },
    Dynamic {
        tag: u8,
        bootstrap: u16,
        name_type: u16,
    },
    MethodHandle {
        kind: u8,
        reference: u16,
    },
    MethodType(u16),
    Other,
}
fn modified_utf8(bytes: &[u8]) -> Result<Vec<u16>, String> {
    let mut out = vec![];
    let mut at = 0;
    while at < bytes.len() {
        let a = bytes[at];
        at += 1;
        if a > 0 && a < 0x80 {
            out.push(a as u16);
            continue;
        }
        let next = |at: usize| -> Result<u8, String> {
            bytes
                .get(at)
                .copied()
                .filter(|b| b & 0xc0 == 0x80)
                .ok_or_else(|| "invalid modified UTF8 continuation".into())
        };
        if a & 0xe0 == 0xc0 {
            let b = next(at)?;
            at += 1;
            let unit = ((a as u16 & 0x1f) << 6) | (b as u16 & 0x3f);
            if unit < 0x80 && !(a == 0xc0 && b == 0x80) {
                return Err("overlong modified UTF8".into());
            }
            out.push(unit);
        } else if a & 0xf0 == 0xe0 {
            let b = next(at)?;
            let c = next(at + 1)?;
            at += 2;
            let unit = ((a as u16 & 0x0f) << 12) | ((b as u16 & 0x3f) << 6) | (c as u16 & 0x3f);
            if unit < 0x800 {
                return Err("overlong modified UTF8".into());
            }
            out.push(unit);
        } else {
            return Err("invalid classfile modified UTF8 lead".into());
        }
    }
    Ok(out)
}
fn utf(pool: &[Pool], index: u16) -> Result<String, String> {
    match pool.get(index as usize) {
        Some(Pool::Utf16(units)) => String::from_utf16(units).map_err(|e| e.to_string()),
        _ => Err("classfile index is not UTF8".into()),
    }
}
fn class(pool: &[Pool], index: u16) -> Result<String, String> {
    match pool.get(index as usize) {
        Some(Pool::Class(name)) => {
            let value = utf(pool, *name)?;
            if value.is_empty()
                || value.starts_with('/')
                || value.ends_with('/')
                || value.contains(['.', ';', '['])
                || value.split('/').any(str::is_empty)
            {
                return Err("invalid class binary name".into());
            }
            Ok(value.replace('/', "."))
        }
        _ => Err("classfile index is not Class".into()),
    }
}
// CONSTANT_Class for CHECKCAST may hold a reference-array descriptor. Do not
// weaken the ordinary owner decoder, which correctly rejects arrays.
fn reference_class_descriptor(pool: &[Pool], index: u16) -> Result<String, String> {
    let Some(Pool::Class(name)) = pool.get(index as usize) else {
        return Err("CHECKCAST operand is not CONSTANT_Class".into());
    };
    let text = utf(pool, *name)?;
    let descriptor = if text.starts_with('[') {
        text
    } else {
        format!("L{};", class(pool, index)?.replace('.', "/"))
    };
    if !matches!(field_descriptor(&descriptor)?, ValueType::Reference(_)) {
        return Err("CHECKCAST target is not a reference descriptor".into());
    }
    Ok(descriptor)
}
fn attributes<'a>(
    reader: &mut Reader<'a>,
    pool: &[Pool],
) -> Result<Vec<(String, &'a [u8])>, String> {
    let mut rows = vec![];
    for _ in 0..reader.u2()? {
        let name = utf(pool, reader.u2()?)?;
        let count = usize::try_from(reader.u4()?).map_err(|e| e.to_string())?;
        rows.push((name, reader.take(count)?));
    }
    Ok(rows)
}
fn constant_value(pool: &[Pool], index: u16) -> Result<ConstantValue, String> {
    match pool.get(index as usize) {
        Some(Pool::Integer(v)) => Ok(ConstantValue::Integer(*v)),
        Some(Pool::Long(v)) => Ok(ConstantValue::Long(*v)),
        Some(Pool::Float(v)) => Ok(ConstantValue::FloatBits(*v)),
        Some(Pool::Double(v)) => Ok(ConstantValue::DoubleBits(*v)),
        Some(Pool::String(index)) => match pool.get(*index as usize) {
            Some(Pool::Utf16(v)) => Ok(ConstantValue::String(v.clone())),
            _ => Err("bad String ConstantValue index".into()),
        },
        _ => Err("invalid ConstantValue pool kind".into()),
    }
}
pub(crate) fn parse(bytes: &[u8]) -> Result<ClassHeader, String> {
    let mut reader = Reader { bytes, at: 0 };
    if reader.u4()? != 0xcafebabe {
        return Err("invalid classfile magic".into());
    }
    reader.u2()?;
    let version = reader.u2()?;
    if !(45..=70).contains(&version) {
        return Err("classfile version outside selected JDK19 profile".into());
    }
    let count = reader.u2()? as usize;
    if count < 1 {
        return Err("empty classfile pool".into());
    }
    let mut pool = vec![Pool::Empty; count];
    let mut index = 1;
    while index < count {
        let current = index;
        let tag = reader.u1()?;
        let value = match tag {
            1 => {
                let count = reader.u2()? as usize;
                Pool::Utf16(modified_utf8(reader.take(count)?)?)
            }
            3 => Pool::Integer(reader.u4()? as i32),
            4 => Pool::Float(reader.u4()?),
            5 | 6 => {
                if index + 1 >= count {
                    return Err("wide pool entry exceeds pool".into());
                }
                let bits = u64::from_be_bytes(reader.take(8)?.try_into().unwrap());
                index += 1;
                if tag == 5 {
                    Pool::Long(bits as i64)
                } else {
                    Pool::Double(bits)
                }
            }
            7 => Pool::Class(reader.u2()?),
            8 => Pool::String(reader.u2()?),
            16 => Pool::MethodType(reader.u2()?),
            19 | 20 => {
                reader.u2()?;
                Pool::Other
            }
            9 | 10 | 11 => Pool::Member {
                tag,
                owner: reader.u2()?,
                name_type: reader.u2()?,
            },
            12 => Pool::NameType {
                name: reader.u2()?,
                descriptor: reader.u2()?,
            },
            17 | 18 => Pool::Dynamic {
                tag,
                bootstrap: reader.u2()?,
                name_type: reader.u2()?,
            },
            15 => {
                let kind = reader.u1()?;
                if !(1..=9).contains(&kind) {
                    return Err("invalid method handle kind".into());
                }
                Pool::MethodHandle {
                    kind,
                    reference: reader.u2()?,
                }
            }
            _ => return Err("unknown classfile pool tag".into()),
        };
        pool[current] = value;
        index += 1;
    }
    let flags = reader.u2()?;
    let binary_name = class(&pool, reader.u2()?)?;
    let super_index = reader.u2()?;
    let superclass = if super_index == 0 {
        None
    } else {
        Some(class(&pool, super_index)?)
    };
    if superclass.is_none() && binary_name != "java.lang.Object" && flags & 0x8000 == 0 {
        return Err("ordinary class other than Object has no superclass".into());
    }
    let mut interfaces = vec![];
    for _ in 0..reader.u2()? {
        interfaces.push(class(&pool, reader.u2()?)?);
    }
    let mut fields = vec![];
    for _ in 0..reader.u2()? {
        let flags = reader.u2()?;
        let name = utf(&pool, reader.u2()?)?;
        let descriptor = utf(&pool, reader.u2()?)?;
        let kind = field_descriptor(&descriptor)?;
        let attrs = attributes(&mut reader, &pool)?;
        let constants = attrs
            .iter()
            .filter(|(name, _)| name == "ConstantValue")
            .collect::<Vec<_>>();
        if constants.len() > 1 {
            return Err("duplicate ConstantValue".into());
        }
        let constant = match constants.as_slice() {
            [(_, bytes)] => {
                if bytes.len() != 2 {
                    return Err("bad ConstantValue length".into());
                }
                Some(constant_value(
                    &pool,
                    u16::from_be_bytes(bytes[..].try_into().unwrap()),
                )?)
            }
            _ => None,
        };
        if let Some(constant) = &constant {
            let valid = matches!(
                (&kind, constant),
                (
                    ValueType::Primitive(
                        PrimitiveType::Boolean
                            | PrimitiveType::Byte
                            | PrimitiveType::Short
                            | PrimitiveType::Char
                            | PrimitiveType::Int
                    ),
                    ConstantValue::Integer(_)
                ) | (
                    ValueType::Primitive(PrimitiveType::Long),
                    ConstantValue::Long(_)
                ) | (
                    ValueType::Primitive(PrimitiveType::Float),
                    ConstantValue::FloatBits(_)
                ) | (
                    ValueType::Primitive(PrimitiveType::Double),
                    ConstantValue::DoubleBits(_)
                )
            ) || matches!((&kind,constant),(ValueType::Reference(name),ConstantValue::String(_))if name=="Ljava/lang/String;");
            if !valid {
                return Err("ConstantValue kind disagrees with declared field descriptor".into());
            }
        }
        if fields
            .iter()
            .any(|field: &FieldHeader| field.name == name && field.descriptor == descriptor)
        {
            return Err("duplicate classfile field".into());
        }
        fields.push(FieldHeader {
            name,
            descriptor,
            flags,
            constant,
        });
    }
    let mut methods = vec![];
    for _ in 0..reader.u2()? {
        let flags = reader.u2()?;
        let name = utf(&pool, reader.u2()?)?;
        let descriptor = utf(&pool, reader.u2()?)?;
        let parsed = method_descriptor(&descriptor)?;
        let slots = parsed
            .parameters()
            .iter()
            .map(|kind| {
                if matches!(
                    kind,
                    ValueType::Primitive(PrimitiveType::Long | PrimitiveType::Double)
                ) {
                    2usize
                } else {
                    1usize
                }
            })
            .sum::<usize>()
            + usize::from(flags & 0x0008 == 0);
        if slots > 255 {
            return Err("method descriptor exceeds JVM parameter-slot limit".into());
        }
        if name == "<clinit>" && (descriptor != "()V" || flags & 0x0008 == 0) {
            return Err("invalid class initializer header".into());
        }
        if name == "<init>" && flags & 0x0008 != 0 {
            return Err("constructor must not be static".into());
        }
        if name == "<init>" && parsed.result != ValueType::Void {
            return Err("constructor descriptor result is not void".into());
        }
        let attrs = attributes(&mut reader, &pool)?;
        let mut code = None;
        for (attribute, bytes) in attrs {
            if attribute == "Code" {
                if code.is_some() || flags & (0x0100 | 0x0400) != 0 {
                    return Err("duplicate/forbidden method Code".into());
                }
                let mut body = Reader { bytes, at: 0 };
                let max_stack = body.u2()?;
                let max_locals = body.u2()?;
                let length = usize::try_from(body.u4()?).map_err(|e| e.to_string())?;
                if length == 0 || length > 65535 {
                    return Err("invalid method Code length".into());
                }
                let instructions = body.take(length)?.to_vec();
                let exception_handlers = body.u2()?;
                for _ in 0..exception_handlers {
                    let start = body.u2()? as usize;
                    let end = body.u2()? as usize;
                    let handler = body.u2()? as usize;
                    let catch = body.u2()?;
                    if start >= end || end > length || handler >= length {
                        return Err("invalid Code exception range".into());
                    }
                    if catch != 0 {
                        class(&pool, catch)?;
                    }
                }
                attributes(&mut body, &pool)?;
                if body.at != bytes.len() {
                    return Err("trailing Code attribute bytes".into());
                }
                // Header-only fixtures may omit Code: absence is not an
                // execution grant or a claim that this is a complete verifier.
                code = Some(MethodCode {
                    bytes: instructions,
                    max_stack,
                    max_locals,
                    exception_handlers,
                });
            }
        }
        if methods
            .iter()
            .any(|method: &MethodHeader| method.name == name && method.descriptor == descriptor)
        {
            return Err("duplicate classfile method".into());
        }
        methods.push(MethodHeader {
            name,
            descriptor,
            flags,
            code,
        });
    }
    let attrs = attributes(&mut reader, &pool)?;
    // Merely mentioning MethodHandles.Lookup in InnerClasses does not nest a
    // top-level lambda factory. Record only this class's own nesting identity.
    // Malformed unused attributes remain unverified by the general census but
    // cannot acquire the independent mechanical-helper profile.
    let own_nesting = attrs.iter().any(|(name, data)| {
        if name == "EnclosingMethod" { return true; }
        if name != "InnerClasses" { return false; }
        if data.len() < 2 { return true; }
        let count = usize::from(u16::from_be_bytes([data[0], data[1]]));
        if data.len() != 2 + count * 8 { return true; }
        data[2..].chunks_exact(8).any(|entry| {
            class(&pool, u16::from_be_bytes([entry[0], entry[1]]))
                .map_or(true, |name| name == binary_name)
        })
    });
    let mut nest_host = None;
    let mut nest_members = vec![];
    let mut seen_members = false;
    let mut structural_nesting = false;
    let mut bootstrap_methods = None;
    for (name, bytes) in attrs {
        if matches!(
            name.as_str(),
            "InnerClasses" | "EnclosingMethod" | "NestHost" | "NestMembers"
        ) {
            structural_nesting = true;
        }
        if name == "BootstrapMethods" {
            if bootstrap_methods.is_some() {
                return Err("duplicate BootstrapMethods".into());
            }
            let mut nested = Reader { bytes, at: 0 };
            let mut entries = vec![];
            for _ in 0..nested.u2()? {
                let handle = nested.u2()?;
                let mut arguments = vec![];
                for _ in 0..nested.u2()? {
                    arguments.push(nested.u2()?);
                }
                entries.push(BootstrapEntry { handle, arguments });
            }
            if nested.at != bytes.len() {
                return Err("invalid BootstrapMethods length".into());
            }
            bootstrap_methods = Some(entries);
        } else if name == "NestHost" {
            if nest_host.is_some() || bytes.len() != 2 {
                return Err("invalid/duplicate NestHost".into());
            }
            nest_host = Some(class(&pool, u16::from_be_bytes(bytes.try_into().unwrap()))?);
        } else if name == "NestMembers" {
            if seen_members {
                return Err("duplicate NestMembers".into());
            }
            seen_members = true;
            let mut nested = Reader { bytes, at: 0 };
            for _ in 0..nested.u2()? {
                nest_members.push(class(&pool, nested.u2()?)?);
            }
            if nested.at != bytes.len() {
                return Err("invalid NestMembers length".into());
            }
        }
    }
    if nest_host.is_some() && seen_members {
        return Err("class declares both NestHost and NestMembers".into());
    }
    if reader.at != bytes.len() {
        return Err("trailing classfile bytes".into());
    }
    Ok(ClassHeader {
        binary_name,
        flags,
        superclass,
        interfaces,
        fields,
        methods,
        nest_host,
        nest_members,
        pool,
        structural_nesting,
        own_nesting,
        major_version: version,
        bootstrap_methods: bootstrap_methods.unwrap_or_default(),
    })
}

/// Compiled expected-wrapper callsite census. This is metadata, not a SOURCE
/// execution/access grant. The caller must bind these tuples to the SAME actual
/// DefinedClass bytes and the compiler's selected callback IDs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct CallbackCallSite {
    callback_id: i32,
    caller_binary: String,
    method_name: String,
    method_descriptor: String,
    bci: u32,
}
impl CallbackCallSite {
    pub(crate) fn callback_id(&self) -> i32 {
        self.callback_id
    }
    pub(crate) fn caller_binary(&self) -> &str {
        &self.caller_binary
    }
    pub(crate) fn method_name(&self) -> &str {
        &self.method_name
    }
    pub(crate) fn method_descriptor(&self) -> &str {
        &self.method_descriptor
    }
    pub(crate) fn bci(&self) -> u32 {
        self.bci
    }
}
#[derive(Debug)]
struct Instruction {
    bci: usize,
    opcode: u8,
    length: usize,
}
fn signed4(bytes: &[u8], at: usize) -> Result<i32, String> {
    Ok(i32::from_be_bytes(
        bytes
            .get(at..at.checked_add(4).ok_or("bytecode offset overflow")?)
            .ok_or("truncated bytecode operand")?
            .try_into()
            .unwrap(),
    ))
}
/// Decode boundaries independently of the thin-wrapper interpreter. A byte
/// resembling invokestatic inside an operand, wide or switch table is never a
/// callsite. Branch targets must point to real instruction starts.
fn instructions(bytes: &[u8]) -> Result<Vec<Instruction>, String> {
    let mut result = Vec::new();
    let mut targets = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        let opcode = bytes[at];
        let length = match opcode {
            0x00..=0x0f
            | 0x1a..=0x35
            | 0x3b..=0x83
            | 0x85..=0x98
            | 0xac..=0xb1
            | 0xbe..=0xbf
            | 0xc2..=0xc3 => 1,
            0x10 | 0x12 | 0x15..=0x19 | 0x36..=0x3a | 0xa9 | 0xbc => 2,
            0x11 | 0x13..=0x14 | 0x84 | 0xb2..=0xb8 | 0xbb | 0xbd | 0xc0..=0xc1 => 3,
            0x99..=0xa8 | 0xc6..=0xc7 => {
                let operand = bytes
                    .get(at + 1..at + 3)
                    .ok_or("truncated branch operand")?;
                targets.push((at, i16::from_be_bytes(operand.try_into().unwrap()) as i32));
                3
            }
            0xb9 | 0xba => 5,
            0xc5 => 4,
            0xc8..=0xc9 => {
                targets.push((at, signed4(bytes, at + 1)?));
                5
            }
            0xc4 => match bytes.get(at + 1) {
                Some(0x15..=0x19 | 0x36..=0x3a | 0xa9) => 4,
                Some(0x84) => 6,
                _ => return Err("invalid wide opcode".into()),
            },
            0xaa | 0xab => {
                let base = at.checked_add(4).ok_or("switch overflow")? & !3;
                if bytes
                    .get(at + 1..base)
                    .ok_or("truncated switch padding")?
                    .iter()
                    .any(|byte| *byte != 0)
                {
                    return Err("nonzero switch padding".into());
                }
                targets.push((at, signed4(bytes, base)?));
                if opcode == 0xaa {
                    let low = signed4(bytes, base + 4)?;
                    let high = signed4(bytes, base + 8)?;
                    let count = i64::from(high) - i64::from(low) + 1;
                    if count <= 0 {
                        return Err("invalid tableswitch range".into());
                    }
                    let count = usize::try_from(count).map_err(|e| e.to_string())?;
                    let end = base
                        .checked_add(12)
                        .and_then(|start| {
                            count
                                .checked_mul(4)
                                .and_then(|size| start.checked_add(size))
                        })
                        .ok_or("tableswitch overflow")?;
                    if end > bytes.len() {
                        return Err("truncated tableswitch".into());
                    }
                    for i in 0..count {
                        targets.push((at, signed4(bytes, base + 12 + i * 4)?));
                    }
                    end - at
                } else {
                    let count = usize::try_from(signed4(bytes, base + 4)?)
                        .map_err(|_| "negative lookupswitch count")?;
                    let end = base
                        .checked_add(8)
                        .and_then(|start| {
                            count
                                .checked_mul(8)
                                .and_then(|size| start.checked_add(size))
                        })
                        .ok_or("lookupswitch overflow")?;
                    if end > bytes.len() {
                        return Err("truncated lookupswitch".into());
                    }
                    let mut previous = None;
                    for i in 0..count {
                        let key = signed4(bytes, base + 8 + i * 8)?;
                        if previous.is_some_and(|previous| previous >= key) {
                            return Err("unordered lookupswitch keys".into());
                        }
                        previous = Some(key);
                        targets.push((at, signed4(bytes, base + 12 + i * 8)?));
                    }
                    end - at
                }
            }
            _ => return Err("reserved/unknown bytecode opcode".into()),
        };
        let end = at
            .checked_add(length)
            .ok_or("instruction length overflow")?;
        if end > bytes.len() {
            return Err("truncated bytecode instruction".into());
        }
        result.push(Instruction {
            bci: at,
            opcode,
            length,
        });
        at = end;
    }
    for (source, offset) in targets {
        let target = i64::try_from(source).map_err(|e| e.to_string())? + i64::from(offset);
        let target = usize::try_from(target).map_err(|_| "branch target before Code")?;
        if !result.iter().any(|instruction| instruction.bci == target) {
            return Err("branch target is not an instruction boundary".into());
        }
    }
    Ok(result)
}
fn pool_member(pool: &[Pool], index: u16) -> Result<(u8, String, String, String), String> {
    let Some(Pool::Member {
        tag,
        owner,
        name_type,
    }) = pool.get(index as usize)
    else {
        return Err("member reference pool kind mismatch".into());
    };
    let Some(Pool::NameType { name, descriptor }) = pool.get(*name_type as usize) else {
        return Err("member NameAndType pool kind mismatch".into());
    };
    Ok((
        *tag,
        class(pool, *owner)?,
        utf(pool, *name)?,
        utf(pool, *descriptor)?,
    ))
}
fn instruction_index(code: &[u8], instruction: &Instruction) -> u16 {
    u16::from_be_bytes([code[instruction.bci + 1], code[instruction.bci + 2]])
}
#[derive(Debug, Clone, Copy)]
enum StackValue {
    Integer(i32),
    One,
    Two,
}
impl StackValue {
    fn width(self) -> usize {
        if matches!(self, Self::Two) { 2 } else { 1 }
    }
}
fn value_width(kind: &ValueType) -> usize {
    if matches!(
        kind,
        ValueType::Primitive(PrimitiveType::Long | PrimitiveType::Double)
    ) {
        2
    } else if matches!(kind, ValueType::Void) {
        0
    } else {
        1
    }
}
fn pop_width(stack: &mut Vec<StackValue>, width: usize) -> Result<StackValue, String> {
    let value = stack.pop().ok_or("thin callback wrapper stack underflow")?;
    if value.width() != width {
        return Err("thin callback wrapper stack width mismatch".into());
    }
    Ok(value)
}
fn push_kind(stack: &mut Vec<StackValue>, kind: &ValueType) {
    match value_width(kind) {
        1 => stack.push(StackValue::One),
        2 => stack.push(StackValue::Two),
        _ => {}
    }
}
impl ClassHeader {
    pub(crate) fn callback_call_sites(
        &self,
        bridge_binary: &str,
        bridge_descriptor: &str,
    ) -> Result<Vec<CallbackCallSite>, String> {
        // One exact ABI, never an overload/name/arity approximation.
        if bridge_descriptor != "(ILjava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;" {
            return Err("unsupported callback native ABI".into());
        }
        let mut output = std::collections::BTreeSet::new();
        for method in &self.methods {
            let Some(code) = &method.code else {
                continue;
            };
            let decoded = instructions(&code.bytes)?;
            let mut selected = std::collections::BTreeSet::new();
            for instruction in &decoded {
                if instruction.opcode != 0xb8 {
                    continue;
                }
                let (tag, owner, name, descriptor) =
                    pool_member(&self.pool, instruction_index(&code.bytes, instruction))?;
                if owner == bridge_binary && name == "invoke" && descriptor == bridge_descriptor {
                    if tag != 10 {
                        return Err("callback requires actual class Methodref".into());
                    }
                    selected.insert(instruction.bci);
                }
            }
            if selected.is_empty() {
                continue;
            }
            if code.exception_handlers != 0
                || decoded.iter().any(|i| {
                    matches!(i.opcode,0x99..=0xab|0xc4|0xc6..=0xc9)
                        || i.opcode == 0xc4 && code.bytes[i.bci + 1] == 0xa9
                })
            {
                return Err(format!(
                    "callback wrapper {}{} has unsupported branch/handler flow",
                    method.name, method.descriptor
                ));
            }
            let mut stack = Vec::new();
            let mut terminal = false;
            for instruction in &decoded {
                if terminal {
                    return Err("unreachable instruction in linear callback wrapper".into());
                }
                let bci = instruction.bci;
                let op = instruction.opcode;
                match op {
                    0x00 => {}
                    0x01 => stack.push(StackValue::One),
                    0x02..=0x08 => stack.push(StackValue::Integer(i32::from(op) - 3)),
                    0x09..=0x0a | 0x0e..=0x0f => stack.push(StackValue::Two),
                    0x0b..=0x0d => stack.push(StackValue::One),
                    0x10 => stack.push(StackValue::Integer(i32::from(code.bytes[bci + 1] as i8))),
                    0x11 => stack.push(StackValue::Integer(i32::from(i16::from_be_bytes([
                        code.bytes[bci + 1],
                        code.bytes[bci + 2],
                    ])))),
                    0x12..=0x14 => {
                        let index = if op == 0x12 {
                            u16::from(code.bytes[bci + 1])
                        } else {
                            instruction_index(&code.bytes, instruction)
                        };
                        match self.pool.get(index as usize) {
                            Some(Pool::Integer(value)) if op != 0x14 => {
                                stack.push(StackValue::Integer(*value))
                            }
                            Some(Pool::Long(_) | Pool::Double(_)) if op == 0x14 => {
                                stack.push(StackValue::Two)
                            }
                            Some(
                                Pool::String(_)
                                | Pool::Class(_)
                                | Pool::Float(_)
                                | Pool::Other
                                | Pool::MethodHandle { .. }
                                | Pool::MethodType(_),
                            ) if op != 0x14 => stack.push(StackValue::One),
                            _ => return Err("unsupported/invalid ldc in callback wrapper".into()),
                        }
                    }
                    0x15..=0x19 => stack.push(if matches!(op, 0x16 | 0x18) {
                        StackValue::Two
                    } else {
                        StackValue::One
                    }),
                    0x1a..=0x2d => stack.push(if matches!((op - 0x1a) / 4, 1 | 3) {
                        StackValue::Two
                    } else {
                        StackValue::One
                    }),
                    0x2e..=0x35 => {
                        pop_width(&mut stack, 1)?;
                        pop_width(&mut stack, 1)?;
                        stack.push(if matches!(op, 0x2f | 0x31) {
                            StackValue::Two
                        } else {
                            StackValue::One
                        });
                    }
                    0x36..=0x3a => {
                        pop_width(&mut stack, if matches!(op, 0x37 | 0x39) { 2 } else { 1 })?;
                    }
                    0x3b..=0x4e => {
                        pop_width(
                            &mut stack,
                            if matches!((op - 0x3b) / 4, 1 | 3) {
                                2
                            } else {
                                1
                            },
                        )?;
                    }
                    0x4f..=0x56 => {
                        pop_width(&mut stack, if matches!(op, 0x50 | 0x52) { 2 } else { 1 })?;
                        pop_width(&mut stack, 1)?;
                        pop_width(&mut stack, 1)?;
                    }
                    0x57 => {
                        pop_width(&mut stack, 1)?;
                    }
                    0x58 => {
                        if pop_width_any(&mut stack)?.width() == 1 {
                            pop_width(&mut stack, 1)?;
                        }
                    }
                    0x59 => {
                        let value = pop_width(&mut stack, 1)?;
                        stack.extend([value, value]);
                    }
                    0x5a => {
                        let a = pop_width(&mut stack, 1)?;
                        let b = pop_width(&mut stack, 1)?;
                        stack.extend([a, b, a]);
                    }
                    0x5f => {
                        let a = pop_width(&mut stack, 1)?;
                        let b = pop_width(&mut stack, 1)?;
                        stack.extend([a, b]);
                    }
                    0x84 => {}
                    0xac..=0xb0 => {
                        pop_width(&mut stack, if matches!(op, 0xad | 0xaf) { 2 } else { 1 })?;
                        terminal = true;
                    }
                    0xb1 => terminal = true,
                    0xb2..=0xb5 => {
                        let (tag, _, _, descriptor) =
                            pool_member(&self.pool, instruction_index(&code.bytes, instruction))?;
                        if tag != 9 {
                            return Err("field opcode requires Fieldref".into());
                        }
                        let kind = field_descriptor(&descriptor)?;
                        if matches!(op, 0xb3 | 0xb5) {
                            pop_width(&mut stack, value_width(&kind))?;
                        }
                        if matches!(op, 0xb4 | 0xb5) {
                            pop_width(&mut stack, 1)?;
                        }
                        if matches!(op, 0xb2 | 0xb4) {
                            push_kind(&mut stack, &kind);
                        }
                    }
                    0xb6..=0xb9 => {
                        let (tag, _, _, descriptor) =
                            pool_member(&self.pool, instruction_index(&code.bytes, instruction))?;
                        if tag != 10 && tag != 11 {
                            return Err("method opcode requires method reference".into());
                        }
                        let descriptor = method_descriptor(&descriptor)?;
                        let mut values = Vec::new();
                        for kind in descriptor.parameters().iter().rev() {
                            values.push(pop_width(&mut stack, value_width(kind))?);
                        }
                        values.reverse();
                        if op != 0xb8 {
                            pop_width(&mut stack, 1)?;
                        }
                        if selected.contains(&bci) {
                            let Some(StackValue::Integer(callback_id)) = values.first() else {
                                return Err(
                                    "callback ID is not a proved integer constant stack operand"
                                        .into(),
                                );
                            };
                            if *callback_id < 0 {
                                return Err("negative callback ID".into());
                            }
                            output.insert(CallbackCallSite {
                                callback_id: *callback_id,
                                caller_binary: self.binary_name.clone(),
                                method_name: method.name.clone(),
                                method_descriptor: method.descriptor.clone(),
                                bci: u32::try_from(bci).map_err(|e| e.to_string())?,
                            });
                        }
                        push_kind(&mut stack, descriptor.result());
                    }
                    0xbb => {
                        if !matches!(
                            self.pool
                                .get(instruction_index(&code.bytes, instruction) as usize),
                            Some(Pool::Class(_))
                        ) {
                            return Err("new requires Class".into());
                        }
                        stack.push(StackValue::One);
                    }
                    0xbc | 0xbd => {
                        pop_width(&mut stack, 1)?;
                        stack.push(StackValue::One);
                    }
                    0xbe => {
                        pop_width(&mut stack, 1)?;
                        stack.push(StackValue::One);
                    }
                    0xbf => {
                        pop_width(&mut stack, 1)?;
                        terminal = true;
                    }
                    0xc0 | 0xc1 => {
                        pop_width(&mut stack, 1)?;
                        stack.push(StackValue::One);
                    }
                    0xc2 | 0xc3 => {
                        pop_width(&mut stack, 1)?;
                    }
                    0xc4 => match code.bytes[bci + 1] {
                        0x15..=0x19 => stack.push(if matches!(code.bytes[bci + 1], 0x16 | 0x18) {
                            StackValue::Two
                        } else {
                            StackValue::One
                        }),
                        0x36..=0x3a => {
                            pop_width(
                                &mut stack,
                                if matches!(code.bytes[bci + 1], 0x37 | 0x39) {
                                    2
                                } else {
                                    1
                                },
                            )?;
                        }
                        0x84 => {}
                        _ => return Err("unsupported wide callback wrapper operation".into()),
                    },
                    0xc5 => {
                        for _ in 0..code.bytes[bci + 3] {
                            pop_width(&mut stack, 1)?;
                        }
                        stack.push(StackValue::One);
                    }
                    _ => {
                        return Err(format!(
                            "unsupported thin callback wrapper opcode {op:02x} at {bci}"
                        ));
                    }
                }
                if stack.iter().map(|value| value.width()).sum::<usize>()
                    > usize::from(code.max_stack)
                {
                    return Err("callback wrapper exceeds max_stack".into());
                }
            }
        }
        Ok(output.into_iter().collect())
    }
}
fn pop_width_any(stack: &mut Vec<StackValue>) -> Result<StackValue, String> {
    stack
        .pop()
        .ok_or_else(|| "thin wrapper stack underflow".into())
}

#[cfg(test)]
#[path = "jvm_class_metadata_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "jvm_cast_helper_metadata_tests.rs"]
mod cast_helper_contracts;

/// Structural constant-pool observations, never resolved JVM members or access.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MemberReferenceKind {
    Field,
    Method,
    InterfaceMethod,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedMemberReference {
    kind: MemberReferenceKind,
    owner: String,
    name: String,
    descriptor: String,
}
impl ResolvedMemberReference {
    pub(crate) fn kind(&self) -> MemberReferenceKind {
        self.kind
    }
    pub(crate) fn owner(&self) -> &str {
        &self.owner
    }
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn descriptor(&self) -> &str {
        &self.descriptor
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedMethodHandle {
    kind: u8,
    member: ResolvedMemberReference,
}
impl ResolvedMethodHandle {
    pub(crate) fn kind(&self) -> u8 {
        self.kind
    }
    pub(crate) fn member(&self) -> &ResolvedMemberReference {
        &self.member
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DynamicConstant {
    name: String,
    descriptor: String,
    bootstrap_index: u16,
}
impl DynamicConstant {
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn bootstrap_index(&self) -> u16 {
        self.bootstrap_index
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BootstrapArgument {
    Integer(i32),
    Long(i64),
    FloatBits(u32),
    DoubleBits(u64),
    String(Vec<u16>),
    Class(String),
    MethodType(String),
    MethodHandle(ResolvedMethodHandle),
    /// A symbolic leaf only. Its bootstrap is NOT executed or recursively
    /// resolved; consumers requiring a fixed literal recipe must reject it.
    Dynamic(DynamicConstant),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedBootstrapMethod {
    handle: ResolvedMethodHandle,
    arguments: Vec<BootstrapArgument>,
}
impl ResolvedBootstrapMethod {
    pub(crate) fn handle(&self) -> &ResolvedMethodHandle {
        &self.handle
    }
    pub(crate) fn arguments(&self) -> &[BootstrapArgument] {
        &self.arguments
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InvokeDynamic {
    name: String,
    descriptor: String,
    bootstrap_index: u16,
    bootstrap: ResolvedBootstrapMethod,
}
impl InvokeDynamic {
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn bootstrap_index(&self) -> u16 {
        self.bootstrap_index
    }
    pub(crate) fn bootstrap(&self) -> &ResolvedBootstrapMethod {
        &self.bootstrap
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InvokeDynamicSite {
    bci: u32,
    pool_index: u16,
    dynamic: InvokeDynamic,
}
/// Exact decoded PUTSTATIC sites. A direct factory is reported only for a
/// branch-free, handler-free method with an immediately preceding INVOKEDYNAMIC.
/// This is classfile evidence, not an original-source identity grant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StaticFieldWriteSite {
    member: ResolvedMemberReference,
    direct_factory: Option<InvokeDynamicSite>,
}
impl StaticFieldWriteSite {
    pub(crate) fn member(&self) -> &ResolvedMemberReference { &self.member }
    pub(crate) fn direct_factory(&self) -> Option<&InvokeDynamicSite> { self.direct_factory.as_ref() }
}
impl InvokeDynamicSite {
    pub(crate) fn bci(&self) -> u32 {
        self.bci
    }
    pub(crate) fn pool_index(&self) -> u16 {
        self.pool_index
    }
    pub(crate) fn dynamic(&self) -> &InvokeDynamic {
        &self.dynamic
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct BootstrapEntry {
    handle: u16,
    arguments: Vec<u16>,
}

fn consumed_name(name: &str, method: bool) -> Result<(), String> {
    if name.is_empty()
        || name.contains(['.', ';', '[', '/'])
        || (method && name.contains(['<', '>']))
    {
        return Err("invalid consumed member/dynamic name".into());
    }
    Ok(())
}
fn consumed_method_descriptor(text: &str, receiver: bool) -> Result<MethodDescriptor, String> {
    let descriptor = method_descriptor(text)?;
    let slots = descriptor
        .parameters()
        .iter()
        .map(|value| match value {
            ValueType::Primitive(PrimitiveType::Long | PrimitiveType::Double) => 2usize,
            _ => 1,
        })
        .sum::<usize>()
        + usize::from(receiver);
    if slots > 255 {
        return Err("consumed method descriptor exceeds255slots".into());
    }
    Ok(descriptor)
}
impl ClassHeader {
    pub(crate) fn static_field_write_sites(&self, name: &str, descriptor: &str) -> Result<Vec<StaticFieldWriteSite>, String> {
        let methods = self.methods.iter().filter(|m|m.name()==name && m.descriptor()==descriptor).collect::<Vec<_>>();
        let [method] = methods.as_slice() else { return Err("field-write census needs one exact method".into()) };
        let code=method.code().ok_or("field-write census requires Code")?;
        let decoded=instructions(code.bytes())?;
        let straight=code.exception_handlers()==0 && decoded.iter().all(|i|!matches!(i.opcode,0x99..=0xab|0xc4|0xc6..=0xc9));
        let dynamic=self.invoke_dynamic_sites(name,descriptor)?;
        let mut sites=vec![];
        for (index,instruction) in decoded.iter().enumerate().filter(|(_,i)|i.opcode==0xb3) {
            let member=self.member_reference(instruction_index(code.bytes(),instruction))?;
            if member.kind()!=MemberReferenceKind::Field {return Err("PUTSTATIC must select a field reference".into())}
            let previous=index.checked_sub(1).and_then(|i|decoded.get(i));
            let direct_factory=if straight {previous.filter(|i|i.opcode==0xba && i.bci+i.length==instruction.bci)
                .and_then(|i|dynamic.iter().find(|site|site.bci()==i.bci as u32)).cloned()} else {None};
            sites.push(StaticFieldWriteSite{member,direct_factory});
        }
        Ok(sites)
    }
    pub(crate) fn bootstrap_method_count(&self) -> usize {
        self.bootstrap_methods.len()
    }
    pub(crate) fn method_type(&self, index: u16) -> Result<String, String> {
        if self.major_version < 51 {
            return Err("MethodType requires classfile51".into());
        }
        let Some(Pool::MethodType(descriptor)) = self.pool.get(index as usize) else {
            return Err("constant pool entry is not MethodType".into());
        };
        let text = utf(&self.pool, *descriptor)?;
        consumed_method_descriptor(&text, false)?;
        Ok(text)
    }
    pub(crate) fn method_handle(&self, index: u16) -> Result<ResolvedMethodHandle, String> {
        if self.major_version < 51 {
            return Err("MethodHandle requires classfile51".into());
        }
        let Some(Pool::MethodHandle { kind, reference }) = self.pool.get(index as usize) else {
            return Err("constant pool entry is not MethodHandle".into());
        };
        let (tag, owner, name, descriptor) = pool_member(&self.pool, *reference)?;
        let valid = match kind {
            1..=4 => tag == 9,
            5 | 8 => tag == 10,
            6 | 7 => tag == 10 || (self.major_version >= 52 && tag == 11),
            9 => tag == 11,
            _ => false,
        };
        if !valid {
            return Err("MethodHandle kind/member tag mismatch".into());
        }
        if *kind <= 4 {
            consumed_name(&name, false)?;
            field_descriptor(&descriptor)?;
        } else {
            let parsed = consumed_method_descriptor(&descriptor, *kind != 6)?;
            if *kind == 8 {
                if name != "<init>" || parsed.result() != &ValueType::Void {
                    return Err("newInvokeSpecial handle requires void <init>".into());
                }
            } else {
                consumed_name(&name, true)?;
            }
        }
        Ok(ResolvedMethodHandle {
            kind: *kind,
            member: ResolvedMemberReference {
                kind: match tag {
                    9 => MemberReferenceKind::Field,
                    10 => MemberReferenceKind::Method,
                    11 => MemberReferenceKind::InterfaceMethod,
                    _ => unreachable!(),
                },
                owner,
                name,
                descriptor,
            },
        })
    }
    fn dynamic_parts(&self, index: u16, invoke: bool) -> Result<DynamicConstant, String> {
        let Some(Pool::Dynamic {
            tag,
            bootstrap,
            name_type,
        }) = self.pool.get(index as usize)
        else {
            return Err("constant pool entry is not Dynamic/InvokeDynamic".into());
        };
        if *tag != if invoke { 18 } else { 17 } {
            return Err("Dynamic and InvokeDynamic are distinct pool tags".into());
        }
        if self.major_version < if invoke { 51 } else { 55 } {
            return Err("dynamic pool tag requires newer classfile".into());
        }
        if self.bootstrap_methods.get(*bootstrap as usize).is_none() {
            return Err("dynamic bootstrap index outside BootstrapMethods".into());
        }
        let Some(Pool::NameType { name, descriptor }) = self.pool.get(*name_type as usize) else {
            return Err("dynamic NameAndType pool kind mismatch".into());
        };
        let name = utf(&self.pool, *name)?;
        consumed_name(&name, invoke)?;
        if name == "<init>" || name == "<clinit>" {
            return Err("reserved dynamic name".into());
        }
        let descriptor = utf(&self.pool, *descriptor)?;
        if invoke {
            consumed_method_descriptor(&descriptor, false)?;
        } else {
            field_descriptor(&descriptor)?;
        }
        Ok(DynamicConstant {
            name,
            descriptor,
            bootstrap_index: *bootstrap,
        })
    }
    fn bootstrap_argument(&self, index: u16) -> Result<BootstrapArgument, String> {
        Ok(match self.pool.get(index as usize) {
            Some(Pool::Integer(v)) => BootstrapArgument::Integer(*v),
            Some(Pool::Long(v)) => BootstrapArgument::Long(*v),
            Some(Pool::Float(v)) => BootstrapArgument::FloatBits(*v),
            Some(Pool::Double(v)) => BootstrapArgument::DoubleBits(*v),
            Some(Pool::String(text)) => match self.pool.get(*text as usize) {
                Some(Pool::Utf16(v)) => BootstrapArgument::String(v.clone()),
                _ => return Err("bootstrap String lacks UTF8".into()),
            },
            Some(Pool::Class(_)) => {
                BootstrapArgument::Class(reference_class_descriptor(&self.pool, index)?)
            }
            Some(Pool::MethodType(_)) => BootstrapArgument::MethodType(self.method_type(index)?),
            Some(Pool::MethodHandle { .. }) => {
                BootstrapArgument::MethodHandle(self.method_handle(index)?)
            }
            Some(Pool::Dynamic { tag: 17, .. }) => {
                BootstrapArgument::Dynamic(self.dynamic_parts(index, false)?)
            }
            _ => return Err("unsupported/nonloadable bootstrap argument pool tag".into()),
        })
    }
    pub(crate) fn bootstrap_method(&self, index: u16) -> Result<ResolvedBootstrapMethod, String> {
        let entry = self
            .bootstrap_methods
            .get(index as usize)
            .ok_or("bootstrap index outside BootstrapMethods")?;
        let handle = self.method_handle(entry.handle)?;
        if !matches!(handle.kind(), 6 | 8) {
            return Err("bootstrap handle must be invokeStatic/newInvokeSpecial".into());
        }
        let arguments = entry
            .arguments
            .iter()
            .map(|i| self.bootstrap_argument(*i))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ResolvedBootstrapMethod { handle, arguments })
    }
    pub(crate) fn invoke_dynamic(&self, index: u16) -> Result<InvokeDynamic, String> {
        let parts = self.dynamic_parts(index, true)?;
        Ok(InvokeDynamic {
            name: parts.name,
            descriptor: parts.descriptor,
            bootstrap_index: parts.bootstrap_index,
            bootstrap: self.bootstrap_method(parts.bootstrap_index)?,
        })
    }
    pub(crate) fn invoke_dynamic_sites(
        &self,
        name: &str,
        descriptor: &str,
    ) -> Result<Vec<InvokeDynamicSite>, String> {
        let matches = self
            .methods
            .iter()
            .filter(|m| m.name() == name && m.descriptor() == descriptor)
            .collect::<Vec<_>>();
        let [method] = matches.as_slice() else {
            return Err("expected one exact method for invokedynamic census".into());
        };
        let code = method.code().ok_or("invokedynamic census requires Code")?;
        let mut sites = vec![];
        for instruction in instructions(code.bytes())? {
            if instruction.opcode != 0xba {
                continue;
            }
            let bci = instruction.bci;
            if code.bytes[bci + 3..bci + 5] != [0, 0] {
                return Err("invokedynamic reserved bytes must be zero".into());
            }
            let pool_index = instruction_index(code.bytes(), &instruction);
            sites.push(InvokeDynamicSite {
                bci: bci as u32,
                pool_index,
                dynamic: self.invoke_dynamic(pool_index)?,
            });
        }
        Ok(sites)
    }
}

// Consumed mechanical-factory constants/code limits. These are structural
// observations only; callers still authenticate complete expected recipes.
impl MethodCode {
    pub(crate) fn max_stack(&self) -> u16 { self.max_stack }
    pub(crate) fn max_locals(&self) -> u16 { self.max_locals }
    pub(crate) fn exception_handlers(&self) -> u16 { self.exception_handlers }
}
impl ClassHeader {
    pub(crate) fn has_own_nesting(&self) -> bool { self.own_nesting }
    pub(crate) fn integer_constant(&self, index: u16) -> Result<i32, String> {
        match self.pool.get(index as usize) {
            Some(Pool::Integer(value)) => Ok(*value),
            _ => Err("consumed pool entry is not Integer".into()),
        }
    }
    pub(crate) fn class_descriptor(&self, index: u16) -> Result<String, String> {
        reference_class_descriptor(&self.pool, index)
    }
    pub(crate) fn member_reference(&self, index: u16) -> Result<ResolvedMemberReference, String> {
        let (tag, owner, name, descriptor) = pool_member(&self.pool, index)?;
        let kind = match tag {
            9 => { field_descriptor(&descriptor)?; MemberReferenceKind::Field },
            10 | 11 => {
                method_descriptor(&descriptor)?;
                if name != "<init>" { consumed_name(&name, true)?; }
                if tag == 10 { MemberReferenceKind::Method } else { MemberReferenceKind::InterfaceMethod }
            },
            _ => return Err("consumed pool entry is not a member reference".into()),
        };
        Ok(ResolvedMemberReference { kind, owner, name, descriptor })
    }
}
