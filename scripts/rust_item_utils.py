"""Shared structural helpers for generated Rust item assembly.

Keep nominal-owner projection here rather than teaching each reconciliation
pass its own approximation of Rust generic syntax.
"""

import re
from functools import cache


_MACRO_DEFINITION_RE = re.compile(
    r"^\s*macro_rules!\s*([A-Za-z_][A-Za-z0-9_]*)\s*[({[]"
)
_MACRO_INVOCATION_RE = re.compile(
    r"^\s*((?:::)?[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*)!\s*[({[]"
)


def _without_reference_prefixes(raw_type: str) -> str:
    target = raw_type.strip()
    while target.startswith("&"):
        target = re.sub(r"^&\s*(?:'[A-Za-z_][A-Za-z0-9_]*\s+)?(?:mut\s+)?", "", target).lstrip()
    return target


def impl_target_name(raw_target: str) -> str:
    """Return the outer declared type name from an impl target.

    Generic arguments and leading reference/dynamic markers do not change the
    nominal owner: ``Comparator<T>`` and ``Comparator`` both belong to
    ``Comparator``.
    """
    target = _without_reference_prefixes(raw_target).removeprefix("dyn ")
    # Object lifetime and auto-trait bounds do not change a dyn target's
    # nominal owner. Project them here for all stripping/reconciliation passes.
    outer_type = target.split("<", 1)[0].split("+", 1)[0].strip()
    return outer_type.rsplit("::", 1)[-1]


def is_dyn_trait_target(raw_target: str) -> bool:
    return _without_reference_prefixes(raw_target).startswith("dyn ")


def retained_carrier_target_name(raw_target: str):
    """Project the nominal owner through identity-preserving shared wrappers.

    A dyn object's lifetime/auto-trait bounds belong to its view, while the
    underlying source trait still owns its coherence implementations.
    """
    target = _without_reference_prefixes(raw_target)
    if target.startswith("dyn "):
        return impl_target_name(target)
    plain = re.fullmatch(r"(?:(?:[A-Za-z_][A-Za-z0-9_]*)::)*([A-Za-z_][A-Za-z0-9_]*)", target)
    if plain:
        return plain.group(1)
    wrapped = re.fullmatch(r"(.+?)\s*<\s*(.+)\s*>", target)
    if not wrapped:
        return None
    wrapper = wrapped.group(1).strip().rsplit("::", 1)[-1]
    if wrapper not in {"Rc", "Arc", "RefCell", "Cell", "Mutex", "RwLock"}:
        return impl_target_name(target)
    return retained_carrier_target_name(wrapped.group(2))


def _impl_header_layout(line: str):
    """Return ``(trait, target, target_start, target_end)`` for an impl header.

    ``trait`` is ``None`` for inherent impls.  Angle brackets are scanned
    structurally so nested bounds such as ``T: View<Box<dyn Any>>`` do not
    truncate the impl generics the way a ``[^>]`` regular expression does.
    """
    text = line.strip()
    if not text.startswith("impl"):
        return None
    index = len("impl")
    if index < len(text) and (text[index].isalnum() or text[index] == "_"):
        return None
    while index < len(text) and text[index].isspace():
        index += 1
    if index < len(text) and text[index] == "<":
        depth = 0
        while index < len(text):
            if text[index] == "<":
                depth += 1
            elif text[index] == ">" and not (index > 0 and text[index - 1] == "-"):
                depth -= 1
                if depth == 0:
                    index += 1
                    break
            index += 1
        if depth != 0:
            return None
        while index < len(text) and text[index].isspace():
            index += 1

    start = index
    depth = 0
    trait_separator = None
    end = None
    while index < len(text):
        ch = text[index]
        if ch == "<":
            depth += 1
        elif ch == ">" and not (index > 0 and text[index - 1] == "-"):
            depth -= 1
            if depth < 0:
                return None
        elif depth == 0:
            if text.startswith(" for ", index):
                trait_separator = index
                index += len(" for ") - 1
            elif ch == "{" or (ch.isspace() and re.match(r"\s+where\b", text[index:])):
                end = index
                break
        index += 1
    if end is None or depth != 0:
        return None
    if trait_separator is None:
        target = text[start:end].strip()
        return (None, target, start, end) if target else None
    trait = text[start:trait_separator].strip()
    target = text[trait_separator + len(" for "):end].strip()
    return (trait, target, trait_separator + len(" for "), end) if trait and target else None


def impl_header_parts(line: str):
    """Return the selected trait/target using the shared structural scan."""
    layout = _impl_header_layout(line)
    return layout[:2] if layout is not None else None


def split_rust_type_arguments(text: str) -> list[str]:
    """Split type arguments without splitting nested types, tuples or arrays."""
    parts, start = [], 0
    depths = {"<": 0, "(": 0, "[": 0, "{": 0}
    closing = {">": "<", ")": "(", "]": "[", "}": "{"}
    for index, ch in enumerate(text):
        if ch in depths:
            depths[ch] += 1
        elif ch in closing and not (ch == ">" and index > 0 and text[index - 1] == "-"):
            depths[closing[ch]] -= 1
        elif ch == "," and not any(depths.values()):
            parts.append(text[start:index].strip())
            start = index + 1
    tail = text[start:].strip()
    if tail:
        parts.append(tail)
    return parts


def expand_inherent_impl_alias(header: str, declaration: str) -> str | None:
    """Expand an impl's alias target, preserving its binders and where clause.

    Rebuilding from the underlying declaration loses fixed arguments: an
    impl on Alias<T> = Store<T, Local<T>> must not become impl<T, B> Store<T, B>.
    Only the target type changes. Unsupported alias syntax remains unexpanded
    rather than silently broadening its implementation's domain.
    """
    alias = re.fullmatch(
        r"\s*pub\s+type\s+([A-Za-z_][A-Za-z0-9_]*)"
        r"(?:\s*<([^=;]+)>)?\s*=\s*(.+?)\s*;\s*", declaration,
    )
    if alias is None:
        return None
    text = header.strip()
    layout = _impl_header_layout(text + " {")
    if layout is None or layout[0] is not None:
        return None
    _, target, start, end = layout
    name, parameters, template = alias.groups()
    applied = re.fullmatch(rf"{re.escape(name)}(?:\s*<(.*)>)?", target)
    if applied is None:
        return None
    params = split_rust_type_arguments(parameters or "")
    args = split_rust_type_arguments(applied.group(1) or "")
    names = [re.match(r"(?:const\s+)?('[A-Za-z_][A-Za-z0-9_]*|[A-Za-z_][A-Za-z0-9_]*)", param) for param in params]
    if len(args) != len(params) or any(match is None for match in names):
        return None
    substitutions = {match.group(1): arg for match, arg in zip(names, args)}
    # Type templates may contain lifetime/const parameters. Preserve quoted
    # literals while substituting tokens, never arbitrary identifier substrings.
    token = re.compile(r'''"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])'|'?[A-Za-z_][A-Za-z0-9_]*''')
    expanded = token.sub(lambda match: substitutions.get(match.group(), match.group()), template)
    return text[:start] + expanded + text[end:]


def inherent_impl_target_name(line: str):
    """Return the nominal target of an inherent generated impl header."""
    parts = impl_header_parts(line)
    if parts is None or parts[0] is not None:
        return None
    return impl_target_name(parts[1])


@cache
def rust_delimiter_scan(line: str, depths: tuple[int, int, int]):
    """Advance Rust (), [] and {} depths while ignoring literals/comments."""
    paren, bracket, brace = depths
    statement_ends = []
    index = 0
    state = "code"
    while index < len(line):
        ch = line[index]
        next_ch = line[index + 1] if index + 1 < len(line) else ""
        if state == "code":
            if ch == "/" and next_ch == "/":
                break
            if ch == "/" and next_ch == "*":
                state = "block_comment"
                index += 2
                continue
            if ch == '"':
                state = "string"
                index += 1
                continue
            if ch == "'":
                # Lifetimes have no closing quote. Treat only a conventional
                # one-character/escaped character token as a char literal.
                if next_ch == "\\":
                    is_char = index + 3 < len(line) and line[index + 3] == "'"
                else:
                    is_char = index + 2 < len(line) and line[index + 2] == "'"
                if is_char:
                    state = "char"
                    index += 1
                    continue
            if ch == "(":
                paren += 1
            elif ch == ")":
                paren -= 1
            elif ch == "[":
                bracket += 1
            elif ch == "]":
                bracket -= 1
            elif ch == "{":
                brace += 1
            elif ch == "}":
                brace -= 1
            elif ch == ";" and (paren, bracket, brace) == (0, 0, 0):
                statement_ends.append(index)
            index += 1
            continue
        if state in {"string", "char"}:
            if ch == "\\":
                index += 2
                continue
            if (state == "string" and ch == '"') or (state == "char" and ch == "'"):
                state = "code"
            index += 1
            continue
        if ch == "*" and next_ch == "/":
            state = "code"
            index += 2
            continue
        index += 1
    return (paren, bracket, brace), tuple(statement_ends)


def rust_delimiter_depths(line: str, depths: tuple[int, int, int]):
    return rust_delimiter_scan(line, depths)[0]


@cache
def has_associated_definitions(impl_text: str) -> bool:
    """Whether a generated impl has an associated type/constant contract.

    Such impls must be selected atomically: combining methods from different
    variants can disagree with their associated definitions. Ignore aliases
    inside method bodies and delimiter-like characters in literal strings.
    """
    if "{" not in impl_text:
        return False
    body = impl_text.split("{", 1)[1].rsplit("}", 1)[0]
    depths = (0, 0, 0)
    for line in body.splitlines():
        if depths == (0, 0, 0) and re.match(
            r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:type\s+|const\s+(?!fn\b))[A-Za-z_]",
            line,
        ):
            return True
        depths = rust_delimiter_depths(line, depths)
    return False


def attached_outer_item_start(lines: list[str], start: int) -> int:
    """Keep outer attributes/doc comments attached when moving an item.

    Reuse the delimiter scanner for multiline/nested attributes and quoted
    brackets. Inner attributes belong to the module, not the following item.
    """
    index = start
    while index > 0:
        previous = lines[index - 1].strip()
        if previous.startswith("///") or previous.startswith("/**") and previous.endswith("*/"):
            index -= 1
            continue
        if not previous.endswith("]"):
            break
        depths = (0, 0, 0)
        candidate = index
        while candidate > 0:
            candidate -= 1
            delta = rust_delimiter_depths(lines[candidate], (0, 0, 0))
            depths = tuple(left + right for left, right in zip(depths, delta))
            if depths == (0, 0, 0):
                if lines[candidate].lstrip().startswith("#["):
                    index = candidate
                break
        if index != candidate:
            break
    return index


def top_level_macro_items(text: str) -> list[dict]:
    """Return top-level ``macro_rules!`` definitions and macro invocations.

    Assembly treats these as ordinary coherence-bearing Rust items: moving a
    trait out of duplicated module preludes must also move macros that generate
    its implementations. The returned start/end offsets are line indexes and
    use the same half-open convention as the merger's other parsed items.
    """
    lines = text.splitlines(keepends=True)
    items = []
    outer_depths = (0, 0, 0)
    index = 0
    while index < len(lines):
        line = lines[index]
        definition = _MACRO_DEFINITION_RE.match(line) if outer_depths == (0, 0, 0) else None
        invocation = _MACRO_INVOCATION_RE.match(line) if outer_depths == (0, 0, 0) else None
        match = definition or invocation
        if match:
            depths = (0, 0, 0)
            end = index
            while end < len(lines):
                depths = rust_delimiter_depths(lines[end], depths)
                end += 1
                if depths == (0, 0, 0):
                    break
            items.append(
                {
                    "kind": "macro_definition" if definition else "macro_invocation",
                    "name": match.group(1),
                    "start": index,
                    "end": end,
                    "text": "".join(lines[index:end]),
                }
            )
            index = end
            continue
        outer_depths = rust_delimiter_depths(line, outer_depths)
        index += 1
    return items


_RUST_CHAR_LITERAL = re.compile(r"'(?:[^'\\\r\n]|\\(?:[nrt0\\'\"]|x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]+\}))'")
_RUST_RAW_LITERAL = re.compile(r'(?:b|c)?r(#+)?"')


@cache
def _rust_code_mask_line(line: str, lexical_state: tuple[str, int]):
    """Carry Rust literal/comment state across lines of an item-copy pass."""
    mode, level = lexical_state
    index = 0
    masked = [ch if ch in "\r\n" else " " for ch in line]
    while index < len(line):
        if mode == "raw":
            end = line.find('"' + '#' * level, index)
            if end < 0:
                return "".join(masked), (mode, level)
            index = end + 1 + level
            mode, level = "code", 0
            continue
        ch, following = line[index], line[index:index + 2]
        if mode == "block":
            if following == "/*":
                level += 1
                index += 2
            elif following == "*/":
                level -= 1
                index += 2
                if level == 0:
                    mode = "code"
            else:
                index += 1
            continue
        if mode in {"string", "char"}:
            if ch == "\\":
                index += 2
            elif ch == ('"' if mode == "string" else "'"):
                mode = "code"
                index += 1
            else:
                index += 1
            continue
        if following == "//":
            break
        if following == "/*":
            mode, level = "block", 1
            index += 2
            continue
        raw = _RUST_RAW_LITERAL.match(line, index)
        if raw:
            mode, level = "raw", len(raw.group(1) or "")
            index = raw.end()
            continue
        if ch == '"':
            mode = "string"
        elif ch == "'" and _RUST_CHAR_LITERAL.match(line, index):
            mode = "char"
        else:
            masked[index] = ch
        index += 1
    return "".join(masked), (mode, level)


@cache
def _rust_structural_brace_line(line: str, lexical_state: tuple[str, int]):
    masked, state = _rust_code_mask_line(line, lexical_state)
    return (masked.count("{"), masked.count("}")), state


def rust_code_mask_lines(lines):
    """Preserve code coordinates while masking cross-line comments/literals."""
    state = ("code", 0)
    for line in lines:
        masked, state = _rust_code_mask_line(line, state)
        yield masked


def rust_semicolon_item_span(lines, start_line: int, start_column: int = 0):
    """Exclusive (line,column) after a known code item's outer semicolon.

    Scan only this item, carrying lexical state across its lines. The caller
    supplies a known item start, not a position inside a literal/comment.
    Parentheses/brackets/braces suffice: angle counting would misread ->.
    """
    depths = {"(": 0, "[": 0, "{": 0}
    closing = {")": "(", "]": "[", "}": "{"}
    state = ("code", 0)
    for index in range(start_line, len(lines)):
        column = start_column if index == start_line else 0
        masked, state = _rust_code_mask_line(lines[index][column:], state)
        if index > start_line and not any(depths.values()) and re.match(
            r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum|trait|impl|mod|use|type)\b", masked
        ):
            raise ValueError(f"unterminated semicolon Rust item before line {index + 1}")
        for offset, ch in enumerate(masked, column):
            if ch in depths:
                depths[ch] += 1
            elif ch in closing:
                depths[closing[ch]] -= 1
                if depths[closing[ch]] < 0:
                    raise ValueError(f"unbalanced semicolon item at line {index + 1}")
            elif ch == ";" and not any(depths.values()):
                return index, offset + 1
    raise ValueError(f"unterminated semicolon Rust item at line {start_line + 1}")


_RUST_TYPE_ITEM_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?type\s+([A-Za-z_][A-Za-z0-9_]*)\b")


def rust_type_alias_item_end(lines, start: int):
    """Shared line-range adapter; None means this is not a type alias."""
    if not _RUST_TYPE_ITEM_RE.match(lines[start]):
        return None
    return rust_semicolon_item_span(lines, start)[0] + 1


_RUST_TYPE_ITEM_AT_RE = re.compile(_RUST_TYPE_ITEM_RE.pattern.removeprefix("^"))
_RUST_NON_SPACE_RE = re.compile(r"\S")
_RUST_NEW_ITEM_AT_RE = re.compile(r"\s*(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum|trait|impl|mod|use|type)\b")
_RUST_DELIMITER_PAIRS = {")": "(", "]": "[", "}": "{"}


@cache
def _rust_masked_delimiter_delta(masked: str, start: int):
    """Immutable balance deltas; independent of the caller's incoming depths."""
    return (
        masked.count("(", start) - masked.count(")", start),
        masked.count("[", start) - masked.count("]", start),
        masked.count("{", start) - masked.count("}", start),
    )


def _rust_advance_standard_delimiters(masked: str, depths: dict[str, int], start: int = 0):
    """Advance parser-local three-int balances over plain masked code.

    Only the four calls below use this path: they construct the depth dict
    locally, receive plain strings from the lexical masker, and use zero or
    nonnegative semicolon coordinates. No intermediate balance is observed.
    The generic helper remains unchanged for all other input contracts.
    """
    paren, bracket, brace = _rust_masked_delimiter_delta(masked, start)
    depths["("] += paren
    depths["["] += bracket
    depths["{"] += brace


def _rust_advance_delimiters(masked, depths, start=0):
    for column in range(start, len(masked)):
        ch = masked[column]
        if ch in depths:
            depths[ch] += 1
        elif ch in _RUST_DELIMITER_PAIRS:
            depths[_RUST_DELIMITER_PAIRS[ch]] -= 1


def _rust_semicolon_span_in_masks(masks, start_line, start_column=0):
    """Scan immutable precomputed code coordinates, never remaining-line copies."""
    depths = {"(": 0, "[": 0, "{": 0}
    for index in range(start_line, len(masks)):
        masked = masks[index]
        column = start_column if index == start_line else 0
        if index > start_line and not any(depths.values()) and _RUST_NEW_ITEM_AT_RE.match(masked):
            raise ValueError(f"unterminated semicolon Rust item before line {index + 1}")
        for offset in range(column, len(masked)):
            ch = masked[offset]
            if ch in depths:
                depths[ch] += 1
            elif ch in _RUST_DELIMITER_PAIRS:
                depths[_RUST_DELIMITER_PAIRS[ch]] -= 1
                if depths[_RUST_DELIMITER_PAIRS[ch]] < 0:
                    raise ValueError(f"unbalanced semicolon item at line {index + 1}")
            elif ch == ";" and not any(depths.values()):
                return index, offset + 1
    raise ValueError(f"unterminated semicolon Rust item at line {start_line + 1}")


def rust_semicolon_assembly_lines(text: str):
    """Separate successors only for aliases outside all (), [] and {} trees.

    One immutable lexical mask and coordinate scans visit each item once.
    Neither span discovery nor next-alias matching copies/relexes full suffixes.
    Literal bytes stay untouched; only whitespace outside finished items moves.
    """
    lines = text.splitlines(keepends=True)
    masks = list(rust_code_mask_lines(lines))
    splits, index, depths = {}, 0, {"(": 0, "[": 0, "{": 0}
    while index < len(lines):
        column = 0
        if not any(depths.values()) and _RUST_TYPE_ITEM_AT_RE.match(masks[index]):
            while True:
                end, stop = _rust_semicolon_span_in_masks(masks, index, column)
                if _RUST_NON_SPACE_RE.search(masks[end], stop):
                    splits.setdefault(end, []).append(stop)
                index, column = end, stop
                if not _RUST_TYPE_ITEM_AT_RE.match(masks[index], column):
                    _rust_advance_standard_delimiters(masks[index], depths, column)
                    break
        else:
            _rust_advance_standard_delimiters(masks[index], depths)
        index += 1
    result = []
    for index, line in enumerate(lines):
        start = 0
        for stop in splits.get(index, []):
            fragment = line[start:stop]
            result.append((fragment.lstrip(" \t") if start else fragment) + "\n")
            start = stop
        result.append(line[start:].lstrip(" \t") if start else line)
    return result


def rust_type_alias_line_extents(lines):
    """Top-level alias start -> (exclusive end line,name), never macro input."""
    masks = list(rust_code_mask_lines(lines))
    result, index, depths = {}, 0, {"(": 0, "[": 0, "{": 0}
    while index < len(lines):
        match = _RUST_TYPE_ITEM_AT_RE.match(masks[index]) if not any(depths.values()) else None
        if match:
            end, stop = _rust_semicolon_span_in_masks(masks, index)
            result[index] = (end + 1, match.group(1))
            # The line adapter's caller normalizes same-line successors first;
            # retain their delimiter context even on unnormalized standalone input.
            _rust_advance_standard_delimiters(masks[end], depths, stop)
            index = end + 1
            continue
        _rust_advance_standard_delimiters(masks[index], depths)
        index += 1
    return result


def rust_type_alias_declaration_parts(lines, start, exclusive_end):
    """Semantic declaration through semicolon, plus unchanged physical trivia.

    A complete trailing line comment or same-line block comment belongs to
    the captured physical item. A block comment continuing beyond that range
    remains an unsupported catalog boundary: never hoist its opening alone.
    """
    item_lines = lines[start:exclusive_end]
    masks, state = [], ("code", 0)
    for line in item_lines:
        masked, state = _rust_code_mask_line(line, state)
        masks.append(masked)
    if state != ("code", 0):
        return None
    end, column = _rust_semicolon_span_in_masks(masks, 0)
    declaration = "".join(item_lines[:end]) + item_lines[end][:column]
    return declaration, "".join(item_lines)


def rust_structural_brace_lines(lines):
    """Count code braces, excluding even multiline literals and nested comments."""
    state = ("code", 0)
    for line in lines:
        counts, state = _rust_structural_brace_line(line, state)
        yield counts


def rust_structural_brace_counts(line: str) -> tuple[int, int]:
    return _rust_structural_brace_line(line, ("code", 0))[0]


def compiler_owned_source_types(text: str) -> set[str]:
    """Read emitted ownership markers attached to unique top-level structs.

    This is assembly ownership, not Java declaration/execution authority. The
    compiler has already checked the current anonymous declaration. Never
    recognize marker-looking text inside strings, raw strings, nested bodies,
    or block comments, and require the actual adjacent nominal declaration.
    """
    # Every accepted marker must contain this exact literal prefix. Avoid
    # scanning marker-free support bundles; marker-present input still takes
    # the complete lexical/adjacency/uniqueness validation below.
    if '// java2rust-source-owned-type:' not in text:
        return set()
    masked = list(text)
    markers = []
    index, brace = 0, 0
    raw_open = re.compile(r'(?:br|r)(#*)"')
    char_literal = re.compile(r"'(?:\\(?:u\{[0-9a-fA-F_]+\}|x[0-9a-fA-F]{2}|.)|[^'\\\n])'")
    while index < len(text):
        start = index
        if text.startswith('//', index):
            end = text.find('\n', index)
            if end < 0:
                end = len(text)
            match = re.fullmatch(r'// java2rust-source-owned-type: ([A-Za-z_][A-Za-z0-9_]*)\s*', text[index:end])
            if brace == 0 and match:
                markers.append((end, match.group(1)))
            index = end
        elif text.startswith('/*', index):
            index += 2
            depth = 1
            while index < len(text) and depth:
                if text.startswith('/*', index):
                    depth += 1
                    index += 2
                elif text.startswith('*/', index):
                    depth -= 1
                    index += 2
                else:
                    index += 1
        else:
            raw = raw_open.match(text, index)
            if raw:
                close = '"' + raw.group(1)
                end = text.find(close, raw.end())
                index = len(text) if end < 0 else end + len(close)
            elif text[index] == '"':
                index += 1
                while index < len(text):
                    if text[index] == '\\':
                        index += 2
                    elif text[index] == '"':
                        index += 1
                        break
                    else:
                        index += 1
            elif text[index] == "'" and (char := char_literal.match(text, index)):
                index = char.end()
            else:
                if text[index] == '{':
                    brace += 1
                elif text[index] == '}':
                    brace -= 1
                index += 1
                continue
        for offset in range(start, min(index, len(text))):
            if masked[offset] != '\n':
                masked[offset] = ' '
    code = ''.join(masked)
    declaration = re.compile(r'\s*(?:#\[[^\n]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?struct\s+([A-Za-z_][A-Za-z0-9_]*)\b')
    # Count actual top-level struct declarations independently of attributes.
    counts = {}
    depth = 0
    for line in code.splitlines():
        if depth == 0 and (match := re.match(r'^\s*(?:pub(?:\([^)]*\))?\s+)?struct\s+([A-Za-z_][A-Za-z0-9_]*)\b', line)):
            counts[match.group(1)] = counts.get(match.group(1), 0) + 1
        depth += line.count('{') - line.count('}')
    return {name for end, name in markers
            if (match := declaration.match(code, end)) and match.group(1) == name
            and counts.get(name) == 1}
