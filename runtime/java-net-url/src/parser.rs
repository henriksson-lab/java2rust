use crate::*;

pub(crate) fn parse(
    spec: Option<&[u16]>,
    handlers: &impl HandlerResolver,
    policy: IpLiteralPolicy,
) -> Result<Parts, UrlError> {
    let spec = spec.ok_or_else(|| {
        UrlError::caused(
            CauseKind::NullPointer,
            text("Cannot invoke \"String.length()\" because \"spec\" is null"),
        )
    })?;
    let mut start = 0;
    let mut end = spec.len();
    while end > 0 && spec[end - 1] <= 32 {
        end -= 1;
    }
    while start < end && spec[start] <= 32 {
        start += 1;
    }
    if starts_ascii_ignore_case(&spec[start..], "url:") {
        start += 4;
    }
    let mut protocol = None;
    if spec.get(start) != Some(&(b'#' as u16)) {
        for i in start..end {
            if spec[i] == b'/' as u16 {
                break;
            }
            if spec[i] == b':' as u16 {
                let candidate = lowercase(&spec[start..i]);
                if valid_protocol(&candidate) {
                    protocol = Some(candidate);
                    start = i + 1;
                }
                break;
            }
        }
    }
    let protocol = protocol.ok_or_else(|| {
        let mut message = text("no protocol: ");
        message.extend(spec);
        UrlError::malformed(message)
    })?;
    let handler = match handlers.lookup(&protocol) {
        HandlerSelection::Builtin(h) => h,
        HandlerSelection::Missing => {
            let mut message = text("unknown protocol: ");
            message.extend(protocol);
            return Err(UrlError::malformed(message));
        }
        HandlerSelection::Unproved => return Err(UrlError::HandlerSelectionUnproved { protocol }),
        HandlerSelection::UntranslatedJava { binary_name } => {
            return Err(UrlError::UntranslatedJavaHandler {
                protocol,
                binary_name,
            });
        }
    };
    let mut fragment = None;
    if let Some(i) = spec[start..]
        .iter()
        .position(|&u| u == b'#' as u16)
        .map(|i| i + start)
    {
        fragment = Some(TextNode::substring(&spec[i + 1..end]));
        end = i;
    }
    let mut parts = Parts {
        protocol: TextNode::allocated(protocol),
        handler,
        authority: None,
        user_info: None,
        host: TextNode::empty_literal(),
        port: -1,
        path: None,
        query: None,
        fragment,
        file: None,
    };
    match handler {
        BuiltinHandler::Jar => parse_jar(&mut parts, spec, start, end, handlers, policy)?,
        BuiltinHandler::Mailto => {
            let body = &spec[start..end];
            if body.iter().all(|&u| flags(u) & 0x40 != 0) {
                return Err(UrlError::caused(
                    CauseKind::Runtime,
                    text("No email address"),
                ));
            }
            set_legacy_file(&mut parts, Some(TextNode::substring(body)));
            parts.fragment = None;
        }
        _ => parse_common(&mut parts, spec, start, end, policy)?,
    }
    validate_host(&parts.host)?;
    parts.retain_file();
    Ok(parts)
}
fn lowercase(input: &[u16]) -> Text {
    if input.iter().all(|&u| u <= 127) {
        input
            .iter()
            .map(|&u| u16::from((u as u8).to_ascii_lowercase()))
            .collect()
    } else {
        java_text_case_runtime::convert(input, java_text_case_runtime::Direction::Lower, "")
            .into_owned()
    }
}
fn valid_protocol(protocol: &[u16]) -> bool {
    !protocol.is_empty()
        && flags(protocol[0]) & 0x80 != 0
        && protocol.iter().all(|&u| {
            flags(u) & 0x80 != 0 || decimal(u).is_some() || matches!(u, 0x2b | 0x2d | 0x2e)
        })
}
fn parse_common(
    parts: &mut Parts,
    spec: &[u16],
    mut start: usize,
    mut end: usize,
    policy: IpLiteralPolicy,
) -> Result<(), UrlError> {
    // The base handler searches the original spec, not a normalized body.
    if start < end
        && let Some(i) = spec.iter().position(|&u| u == b'?' as u16)
        && i < end
    {
        parts.query = Some(TextNode::substring(&spec[i + 1..end]));
        end = i;
    }
    let body = &spec[start..end];
    if body.starts_with(&text("//")) && !body.starts_with(&text("////")) {
        start += 2;
        let stop = spec[start..end]
            .iter()
            .position(|&u| u == b'/' as u16)
            .map_or(end, |i| i + start);
        let authority = TextNode::substring(&spec[start..stop]);
        let ats = authority
            .iter()
            .enumerate()
            .filter(|(_, u)| **u == b'@' as u16)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        let host = if ats.len() > 1 {
            TextNode::empty_literal()
        } else if let Some(&at) = ats.first() {
            parts.user_info = Some(authority.slice(0, at));
            authority.slice(at + 1, authority.len())
        } else {
            authority.clone()
        };
        if host.first() == Some(&(b'[' as u16)) {
            let close = host
                .iter()
                .position(|&u| u == b']' as u16)
                .filter(|&i| i > 2)
                .ok_or_else(|| invalid_authority(&authority))?;
            parts.host = host.slice(0, close + 1);
            if !crate::ip::valid_v6(&host[1..close], policy) {
                let mut message = text("Invalid host: ");
                message.extend_from_slice(parts.host.units());
                return Err(UrlError::caused(CauseKind::IllegalArgument, message));
            }
            if close + 1 < host.len() {
                if host[close + 1] != b':' as u16 {
                    return Err(invalid_authority(&authority));
                }
                if close + 2 < host.len() {
                    parts.port = parse_port(&host[close + 2..])?;
                }
            }
        } else if let Some(colon) = host.iter().position(|&u| u == b':' as u16) {
            parts.host = host.slice(0, colon);
            if colon + 1 < host.len() {
                parts.port = parse_port(&host[colon + 1..])?;
            }
        } else {
            parts.host = host;
        }
        if parts.port < -1 {
            return Err(UrlError::caused(
                CauseKind::IllegalArgument,
                text(&format!("Invalid port number :{}", parts.port)),
            ));
        }
        parts.authority = Some(authority);
        start = stop;
    }
    parts.path = Some(TextNode::substring(&spec[start..end]));
    Ok(())
}
fn invalid_authority(authority: &[u16]) -> UrlError {
    let mut message = text("Invalid authority field: ");
    message.extend(authority);
    UrlError::caused(CauseKind::IllegalArgument, message)
}
fn parse_port(port: &[u16]) -> Result<i32, UrlError> {
    let mut index = 0;
    let negative = port.first() == Some(&(b'-' as u16));
    if negative || port.first() == Some(&(b'+' as u16)) {
        index += 1;
    }
    let failure = |index: usize| {
        let mut message = text(&format!("Error at index {index} in: \""));
        message.extend(port);
        message.push(b'"' as u16);
        UrlError::caused(CauseKind::NumberFormat, message)
    };
    if index == port.len() {
        return Err(failure(index));
    }
    let limit = if negative {
        i32::MIN as i64
    } else {
        -(i32::MAX as i64)
    };
    let mut value = 0i64;
    while index < port.len() {
        let digit = decimal(port[index]).ok_or_else(|| failure(index))?;
        let next = value * 10 - i64::from(digit);
        if next < limit {
            return Err(failure(index));
        }
        value = next;
        index += 1;
    }
    Ok(if negative {
        value as i32
    } else {
        (-value) as i32
    })
}
fn set_legacy_file(parts: &mut Parts, file: Option<TextNode>) {
    if let Some(file) = file {
        if let Some(i) = file.iter().rposition(|&u| u == b'?' as u16) {
            parts.path = Some(file.slice(0, i));
            parts.query = Some(file.slice(i + 1, file.len()));
        } else {
            parts.path = Some(file);
        }
    }
}
fn parse_jar(
    parts: &mut Parts,
    spec: &[u16],
    start: usize,
    end: usize,
    handlers: &impl HandlerResolver,
    policy: IpLiteralPolicy,
) -> Result<(), UrlError> {
    // JAR re-reads the fragment through the full original String length.
    let hash = spec[end..]
        .iter()
        .position(|&u| u == b'#' as u16)
        .map(|i| i + end);
    parts.fragment = hash.map(|i| TextNode::substring(&spec[i + 1..]));
    let body = &spec[start..end];
    if starts_ascii_ignore_case(body, "jar:") {
        return Err(UrlError::caused(
            CauseKind::NullPointer,
            text("Nested JAR URLs are not supported"),
        ));
    }
    if !starts_ascii_ignore_case(spec, "jar:") {
        if hash == Some(start) {
            set_legacy_file(parts, None);
            return Ok(());
        }
        let message = if body.first() == Some(&(b'/' as u16)) {
            "Cannot invoke \"String.length()\" because \"spec\" is null"
        } else {
            "Cannot invoke \"String.lastIndexOf(int)\" because \"ctxFile\" is null"
        };
        return Err(UrlError::caused(CauseKind::NullPointer, text(message)));
    }
    let bang = body
        .windows(2)
        .rposition(|pair| pair == [b'!' as u16, b'/' as u16])
        .ok_or_else(|| UrlError::caused(CauseKind::NullPointer, text("no !/ in spec")))?;
    if let Err(error) = parse(Some(&body[..bang]), handlers, policy) {
        match error {
            UrlError::Malformed(error) => {
                let mut message = text("invalid url: ");
                message.extend(body);
                message.extend(text(" (java.net.MalformedURLException: "));
                message.extend(error.message());
                message.push(b')' as u16);
                return Err(UrlError::caused(CauseKind::NullPointer, message));
            }
            capability => return Err(capability),
        }
    }
    set_legacy_file(parts, Some(TextNode::substring(body)));
    Ok(())
}
fn validate_host(host: &[u16]) -> Result<(), UrlError> {
    const OTHERS: &[u16] = &[
        0x2047, 0x2048, 0x2049, 0x2100, 0x2101, 0x2105, 0x2106, 0x2a74, 0xfe55, 0xfe56, 0xfe5f,
        0xfe6b, 0xff03, 0xff0f, 0xff1a, 0xff1f, 0xff20,
    ];
    if let Some(&unit) = host
        .iter()
        .find(|&&u| u < 32 || u == 127 || u == b'/' as u16 || OTHERS.contains(&u))
    {
        let mut message = text("Illegal character found in host: ");
        match unit {
            10 => message.extend(text("LF")),
            13 => message.extend(text("CR")),
            0..=31 | 127 => message.extend(text(&format!("control char (code={unit})"))),
            _ => {
                message.push(b'\'' as u16);
                message.push(unit);
                message.push(b'\'' as u16);
            }
        }
        return Err(UrlError::caused(CauseKind::IllegalArgument, message));
    }
    Ok(())
}
