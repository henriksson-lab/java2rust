#!/usr/bin/env python3
import argparse
import re
from collections import defaultdict
from functools import cache
from pathlib import Path

from rust_item_utils import rust_semicolon_item_span, rust_type_alias_declaration_parts, rust_semicolon_assembly_lines, rust_type_alias_line_extents, rust_type_alias_item_end, attached_outer_item_start, compiler_owned_source_types, expand_inherent_impl_alias, has_associated_definitions, impl_target_name, split_rust_type_arguments, inherent_impl_target_name, is_dyn_trait_target, rust_delimiter_scan, top_level_macro_items
from rust_item_utils import rust_code_mask_lines


# Private helper types can be representation dependencies of a public support
# carrier (for example an enum/state pair behind an Rc<RefCell<_>>).  They are
# top-level support items just like public facades and must participate in the
# same nominal dependency closure.  Visibility is widened to `pub(crate)` only
# when such an item is actually promoted to crate-root shared support.
TYPE_RE = re.compile(
    r"^\s*(?:(?:pub(?:\(crate\))?)\s+)?(struct|enum)\s+([A-Za-z_][A-Za-z0-9_]*)"
)
TRAIT_DECL_RE = re.compile(
    r"^\s*(?:pub(?:\(crate\))?\s+)?trait\s+([A-Za-z_][A-Za-z0-9_]*)\b",
    re.MULTILINE,
)
ALIAS_RE = re.compile(
    r"^\s*(?:pub(?:\(crate\))?\s+)?type\s+([A-Za-z_][A-Za-z0-9_]*)"
    r"(?:\s*<[^=;]+>)?\s*=\s*(.+?)\s*;\s*$",
    re.DOTALL,
)
TRAIT_IMPL_RE = re.compile(
    r"^\s*impl(?:\s*<.*>)?\s+(.+?)\s+for\s+(.+?)\s*(?:\{|where\b)"
)
FROM_TRAIT_RE = re.compile(
    r"^From<\s*(?:&\s*(?:'[A-Za-z_][A-Za-z0-9_]*\s+)?(?:mut\s+)?)?"
    r"([A-Za-z_][A-Za-z0-9_]*)(?:<.*>)?\s*>$"
)
FN_RE = re.compile(
    r"^\s*(?:pub(?:\(crate\))?\s+)?(?:const\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)\b"
)
TOP_LEVEL_VALUE_RE = re.compile(
    r"^\s*(?:pub(?:\(crate\))?\s+)?(?:const|static(?:\s+mut)?)\s+"
    r"([A-Za-z_][A-Za-z0-9_]*)\b"
)
FUNCTION_REFERENCE_RE = re.compile(
    r"\b([A-Za-z_][A-Za-z0-9_]*)\s*(?:<|\()"
)
IDENTIFIER_RE = re.compile(r"\b[A-Za-z_][A-Za-z0-9_]*\b")
# A `const fn` is a method, not an associated constant.  Keeping `fn` out of
# this match matters because constants and methods have different terminators.
CONST_RE = re.compile(
    r"^\s*(?:pub(?:\([^)]*\))?\s+)?const\s+(?!fn\b)([A-Za-z_][A-Za-z0-9_]*)\b"
)
STATIC_METHOD_CALL_RE_TEMPLATE = r"\b{}\s*::\s*{}\s*(?:<|\()"
INSTANCE_METHOD_CALL_RE_TEMPLATE = r"\.\s*{}\s*(?:<|\()"


class CompleteAliasMatch:
    """Semantic groups with the complete physical declaration/trivia retained."""
    def __init__(self, match, text):
        self._match, self._text = match, text

    def group(self, index=0):
        return self._text if index == 0 else self._match.group(index)


def alias_match_at(lines: list[str], index: int, alias_spans):
    """Parse only semantic code; retain trailing comments in catalog text."""
    extent = alias_spans.get(index)
    if extent is None:
        return None
    parts = rust_type_alias_declaration_parts(lines, index, extent[0])
    if parts is None:
        return None
    declaration, text = parts
    match = ALIAS_RE.match(declaration)
    return CompleteAliasMatch(match, text) if match is not None else None


def alias_matches_from_text(text: str):
    lines = rust_semicolon_assembly_lines(text)
    alias_spans = rust_type_alias_line_extents(lines)
    return [match for index in alias_spans
            if (match := alias_match_at(lines, index, alias_spans)) is not None]


def carrier_shadow_names(text: str) -> set[str]:
    # A source/facade declaration or alias named Rc is not std::rc::Rc.
    return declared_type_names_from_text(text) | {
        match.group(1) for match in alias_matches_from_text(text)
    }


def retained_impl_owner(raw_target: str) -> str | None:
    """Project only explicitly canonical identity-preserving carriers.

    The original outer owner remains a separate association. This projection
    never turns alien::Rc<T> or a source-defined Rc<T> into std::rc::Rc<T>.
    Qualified terminal owners are not assigned to an unrelated local leaf.
    """
    target = raw_target.strip()
    while target.startswith("&"):
        target = re.sub(r"^&\s*(?:'[A-Za-z_][A-Za-z0-9_]*\s+)?(?:mut\s+)?", "", target).strip()
    native_paths = {
        "std::rc::Rc", "alloc::rc::Rc", "std::sync::Arc", "alloc::sync::Arc",
        "std::cell::RefCell", "core::cell::RefCell", "std::cell::Cell", "core::cell::Cell",
        "std::sync::Mutex", "std::sync::RwLock",
    }
    traversed = False
    while True:
        match = re.fullmatch(r"([A-Za-z_][A-Za-z0-9_:]*)\s*<(.+)>", target)
        path = (match.group(1) if match else target).strip()
        native = path in native_paths
        if match and native:
            arguments = split_rust_type_arguments(match.group(2))
            if len(arguments) != 1:
                return None
            target = arguments[0].strip()
            traversed = True
            continue
        if not traversed:
            return None
        # Generic arguments do not change the local nominal declaration, but
        # an arbitrary namespace does: alien::Owner is not local Owner.
        return path if re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", path) else None


def impl_target_wraps_type(raw_target: str, type_name: str, shadowed: set[str] | None = None) -> bool:
    target = raw_target.strip().removeprefix("&mut ").removeprefix("&").removeprefix("dyn ")
    # A source-defined generic Rc<T> owns its own impls; its spelling must
    # never be reinterpreted as a standard reference-counted carrier.
    nominal = target.split("<", 1)[0].strip()
    if nominal == type_name:
        return True
    if retained_impl_owner(target) == type_name:
        return True
    # Preserve the old direct, nongeneric bare Rc/Arc compatibility route,
    # but never widen it to a source-defined or foreign qualified Rc/Arc.
    match = re.fullmatch(r"(Rc|Arc)\s*<\s*([A-Za-z_][A-Za-z0-9_]*)\s*>", target)
    return bool(match and match.group(1) not in (set() if shadowed is None else shadowed) and match.group(2) == type_name)


def trait_impl_name(raw_trait: str) -> str:
    trait = raw_trait.strip()
    if trait.startswith("From<"):
        return "From"
    trait = trait.split("<", 1)[0]
    return trait.rsplit("::", 1)[-1]


def boxed_dyn_trait_target_name(raw_target: str):
    target = raw_target.strip()
    match = re.search(
        r"(?:^|::)Box\s*<\s*dyn\s+([A-Za-z_][A-Za-z0-9_]*)",
        target,
    )
    return match.group(1) if match else None


def is_boxed_trait_conversion(raw_trait: str, raw_target: str) -> bool:
    source = re.fullmatch(r"(?:[A-Za-z_][A-Za-z0-9_]*::)*From<(.*)>", raw_trait.strip())
    return bool(
        source
        and boxed_dyn_trait_target_name(source.group(1))
        and boxed_dyn_trait_target_name(raw_target)
    )


@cache
def private_support_types(path: Path) -> set[str]:
    """Internal representation carriers can follow the primary declaration."""
    names = set()
    depth = 0
    lines = rust_semicolon_assembly_lines(path.read_text())
    alias_spans = rust_type_alias_line_extents(lines)
    for index, line in enumerate(lines):
        if depth == 0 and not re.match(r"^\s*pub\s+", line):
            if match := TYPE_RE.match(line):
                names.add(match.group(2))
            if match := alias_match_at(lines, index, alias_spans):
                names.add(match.group(1))
        depth += brace_delta(line)
    return names


def is_char_literal_start(line: str, index: int) -> bool:
    next_index = index + 1
    if next_index >= len(line):
        return False
    if line[next_index] == "\\":
        return index + 3 < len(line) and line[index + 3] == "'"
    return index + 2 < len(line) and line[index + 2] == "'"


@cache
def brace_delta(line: str) -> int:
    """Return the structural brace delta for one generated Rust line.

    Assembly deliberately makes several independent top-level-item passes over
    the raw modules. Those modules also share a large generated support
    prelude, so the same line was previously scanned character-by-character
    millions of times. The result depends only on immutable line text; caching
    it preserves every caller's parser state while reducing the repeated work
    to one scan per distinct generated line.
    """
    delta = 0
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
            if ch == "'" and is_char_literal_start(line, index):
                state = "char"
                index += 1
                continue
            if ch == "{":
                delta += 1
            elif ch == "}":
                delta -= 1
            index += 1
            continue
        if state == "string":
            if ch == "\\":
                index += 2
                continue
            if ch == '"':
                state = "code"
            index += 1
            continue
        if state == "char":
            if ch == "\\":
                index += 2
                continue
            if ch == "'":
                state = "code"
            index += 1
            continue
        if state == "block_comment":
            if ch == "*" and next_ch == "/":
                state = "code"
                index += 2
                continue
            index += 1
    return delta


def source_type_for(path: Path) -> str:
    stem = path.stem
    match = re.match(r"^\d+_(.+)$", stem)
    return match.group(1) if match else stem


def source_owned_nested_type_name(source_type: str, name: str) -> bool:
    if name == source_type or not name.startswith(source_type):
        return False
    suffix = name[len(source_type) :]
    if suffix.startswith("_"):
        suffix = suffix[1:]
    return bool(suffix) and suffix[0].isupper()


def remove_duplicate_top_level_aliases(path: Path) -> None:
    """Keep the last declaration of an identical local compatibility alias.

    Nested source lowering can emit an early facade alias and then repeat the
    same alias beside the authoritative nested declaration.  The latter owns
    the source identity; retaining both is always an invalid Rust namespace.
    """
    lines = rust_semicolon_assembly_lines(path.read_text())
    alias_spans = rust_type_alias_line_extents(lines)
    aliases = defaultdict(list)
    depth = 0
    for index, line in enumerate(lines):
        if depth == 0 and (match := alias_match_at(lines, index, alias_spans)):
            aliases[(match.group(1), impl_target_name(match.group(2)))].append(index)
        depth += brace_delta(line)
    remove = {
        line_index
        for indices in aliases.values()
        for index in indices[:-1]
        for line_index in range(index, item_end(lines, index))
    }
    if remove:
        path.write_text("".join(line for index, line in enumerate(lines) if index not in remove))


def item_end(lines: list[str], start: int) -> int:
    alias_end = rust_type_alias_item_end(lines, start)
    if alias_end is not None:
        return alias_end
    depth = 0
    saw_body = False
    for index in range(start, len(lines)):
        if "{" in lines[index]:
            saw_body = True
        depth += brace_delta(lines[index])
        if saw_body and depth <= 0:
            return index + 1
        if not saw_body and ";" in lines[index]:
            return index + 1
    return len(lines)


def impl_header_text(lines: list[str], start: int) -> str:
    """Join a top-level impl header that rustfmt split before its body.

    Generated support contains both ``impl Trait for Type`` followed by a
    multiline ``where`` clause and trait/target splits where ``for Type`` is
    on the next line.  Reconciliation must classify the whole header before
    deciding ownership; treating only its first line silently drops coherent
    implementations from the assembled crate.
    """
    first = lines[start]
    if not first.lstrip().startswith("impl"):
        return first
    fragments = []
    for index in range(start, min(len(lines), start + 32)):
        fragment = lines[index].strip()
        if fragment:
            fragments.append(fragment)
        joined = " ".join(fragments)
        if "{" in fragment or ";" in fragment:
            return joined
        if re.search(r"\bwhere\b", fragment):
            return joined
    return " ".join(fragments)


def attached_start(lines: list[str], start: int) -> int:
    return attached_outer_item_start(lines, start)


@cache
def prelude_support_types(path: Path) -> set[str]:
    source_type = source_type_for(path)
    source_owned_nested_types = prelude_source_owned_nested_types(path)
    lines = rust_semicolon_assembly_lines(path.read_text())
    names = set()
    depth = 0
    for index, line in enumerate(lines):
        if depth == 0:
            match = TYPE_RE.match(line)
            if match:
                name = match.group(2)
                if name == source_type:
                    break
                if name in source_owned_nested_types:
                    depth += brace_delta(line)
                    continue
                names.add(name)
            trait_match = TRAIT_DECL_RE.match(line)
            if trait_match:
                names.add(trait_match.group(1))
        depth += brace_delta(line)
    return names


@cache
def prelude_alias_declarations(path: Path) -> list[tuple[str, str]]:
    source_type = source_type_for(path)
    lines = rust_semicolon_assembly_lines(path.read_text())
    alias_spans = rust_type_alias_line_extents(lines)
    aliases = []
    depth = 0
    for index, line in enumerate(lines):
        if depth == 0:
            type_match = TYPE_RE.match(line)
            if type_match and type_match.group(2) == source_type:
                break
            alias_match = alias_match_at(lines, index, alias_spans)
            if alias_match:
                aliases.append(
                    (alias_match.group(1), alias_match.group(0).strip())
                )
        depth += brace_delta(line)
    return aliases


@cache
def prelude_aliases(path: Path) -> list[tuple[str, str]]:
    return [(name, impl_target_name(alias_matches_from_text(declaration)[0].group(2)))
            for name, declaration in prelude_alias_declarations(path)]


@cache
def prelude_source_owned_nested_types(path: Path) -> set[str]:
    # A concatenated Java name alone is not proof of nesting: for example,
    # java.io.SequenceInputStream is unrelated to a source class named
    # Sequence.  Generated nested classes have both a prelude facade and the
    # concrete declaration before their enclosing primary type, which gives us
    # a structural signal instead of relying on a name prefix alone.
    nested = set(duplicate_source_owned_nested_last_decl_starts(path))
    nested.update(compiler_owned_source_types(path.read_text()))
    source_type = source_type_for(path)
    lines = rust_semicolon_assembly_lines(path.read_text())
    alias_spans = rust_type_alias_line_extents(lines)
    declared = set()
    aliases = []
    depth = 0
    for index, line in enumerate(lines):
        if depth == 0:
            type_match = TYPE_RE.match(line)
            if type_match:
                name = type_match.group(2)
                if name == source_type:
                    break
                declared.add(name)
            if alias_match := alias_match_at(lines, index, alias_spans):
                aliases.append(
                    (alias_match.group(1), impl_target_name(alias_match.group(2)))
                )
        depth += brace_delta(line)
    # A flattened declaration plus its simple-name alias is the emitted form
    # of a Java nested source type. The prefix alone is insufficient evidence
    # (`SequenceInputStream` is not nested in `Sequence`), while this pair is
    # produced deliberately by nested-type lowering.
    nested.update(
        target
        for _alias, target in aliases
        if target in declared and target.startswith(f"{source_type}_")
    )
    # Java permits additional package-private top-level declarations in the
    # same file. The translator emits those concrete source declarations after
    # the filename's primary type, whereas synthesized support facades live in
    # the prelude. Treat every post-primary declaration as source-owned so a
    # duplicate facade in another module cannot promote only the declaration
    # while discarding wrapper coherence impls such as `Trait for Arc<Helper>`.
    after_primary = False
    depth = 0
    for index, line in enumerate(lines):
        if depth == 0:
            type_match = TYPE_RE.match(line)
            trait_match = TRAIT_DECL_RE.match(line)
            if type_match and type_match.group(2) == source_type:
                after_primary = True
            elif after_primary and type_match:
                nested.add(type_match.group(2))
            elif after_primary and trait_match:
                nested.add(trait_match.group(1))
        depth += brace_delta(line)
    return nested


@cache
def prelude_from_impls(path: Path) -> list[tuple[str, str]]:
    source_type = source_type_for(path)
    source_owned_nested_types = prelude_source_owned_nested_types(path)
    lines = rust_semicolon_assembly_lines(path.read_text())
    impls = []
    depth = 0
    for index, line in enumerate(lines):
        if depth == 0:
            type_match = TYPE_RE.match(line)
            if type_match and type_match.group(2) == source_type:
                break
            trait_match = TRAIT_IMPL_RE.match(impl_header_text(lines, index))
            if trait_match:
                from_match = FROM_TRAIT_RE.match(trait_match.group(1).strip())
                if from_match:
                    from_name = from_match.group(1)
                    to_name = impl_target_name(trait_match.group(2))
                    if not (
                        from_name in source_owned_nested_types
                        or to_name in source_owned_nested_types
                    ):
                        impls.append((from_name, to_name))
        depth += brace_delta(line)
    return impls


@cache
def prelude_trait_impls(path: Path) -> list[tuple[str, str]]:
    source_type = source_type_for(path)
    lines = rust_semicolon_assembly_lines(path.read_text())
    impls = []
    declared_traits = set()
    depth = 0
    for index, line in enumerate(lines):
        if depth == 0:
            type_match = TYPE_RE.match(line)
            if type_match and type_match.group(2) == source_type:
                break
            trait_decl_match = TRAIT_DECL_RE.match(line)
            if trait_decl_match:
                declared_traits.add(trait_decl_match.group(1))
            trait_match = TRAIT_IMPL_RE.match(impl_header_text(lines, index))
            if trait_match and trait_impl_name(trait_match.group(1)) in declared_traits:
                impls.append(
                    (
                        trait_impl_name(trait_match.group(1)),
                        impl_target_name(trait_match.group(2)),
                    )
                )
        depth += brace_delta(line)
    return impls


@cache
def prelude_types_redeclared_after_primary(path: Path) -> set[str]:
    source_type = source_type_for(path)
    lines = rust_semicolon_assembly_lines(path.read_text())
    prelude = set()
    redeclared = set()
    depth = 0
    after_primary = False
    for line in lines:
        if depth == 0:
            type_match = TYPE_RE.match(line)
            if type_match:
                name = type_match.group(2)
                if after_primary:
                    if name in prelude and not source_owned_nested_type_name(source_type, name):
                        redeclared.add(name)
                elif name == source_type:
                    after_primary = True
                elif not source_owned_nested_type_name(source_type, name):
                    prelude.add(name)
        depth += brace_delta(line)
    return redeclared


@cache
def duplicate_prelude_types_before_primary(path: Path) -> set[str]:
    source_type = source_type_for(path)
    lines = rust_semicolon_assembly_lines(path.read_text())
    counts = defaultdict(int)
    depth = 0
    for line in lines:
        if depth == 0:
            type_match = TYPE_RE.match(line)
            if type_match:
                name = type_match.group(2)
                if name == source_type:
                    break
                if source_owned_nested_type_name(source_type, name):
                    depth += brace_delta(line)
                    continue
                counts[name] += 1
        depth += brace_delta(line)
    return {name for name, count in counts.items() if count > 1}


def duplicate_source_owned_nested_last_decl_starts(path: Path) -> dict[str, int]:
    source_type = source_type_for(path)
    lines = rust_semicolon_assembly_lines(path.read_text())
    starts_by_name = defaultdict(list)
    depth = 0
    index = 0
    while index < len(lines):
        line = lines[index]
        if depth == 0:
            type_match = TYPE_RE.match(line)
            if type_match:
                name = type_match.group(2)
                if name == source_type:
                    break
                if source_owned_nested_type_name(source_type, name):
                    starts_by_name[name].append(attached_start(lines, index))
        depth += brace_delta(line)
        index += 1
    return {
        name: starts[-1]
        for name, starts in starts_by_name.items()
        if len(starts) > 1
    }


def parse_items(
    path: Path,
    selected: set[str],
    known_source_owned_nested_types: set[str] | None = None,
) -> list[dict]:
    source_type = source_type_for(path)
    source_owned_nested_types = (
        prelude_source_owned_nested_types(path)
        if known_source_owned_nested_types is None
        else known_source_owned_nested_types
    )
    lines = rust_semicolon_assembly_lines(path.read_text())
    alias_spans = rust_type_alias_line_extents(lines)
    carrier_shadows = carrier_shadow_names("".join(lines)) | selected
    items = []
    depth = 0
    index = 0
    after_primary = False
    redeclared_after_primary = prelude_types_redeclared_after_primary(path)

    def owns_source_name(name: str) -> bool:
        # Ownership belongs to the concrete source item, not to an earlier
        # facade with the same name. Preserve post-primary source declarations
        # while allowing their stale prelude shadows to be removed.
        return name in source_owned_nested_types and (
            after_primary or name not in redeclared_after_primary
        )

    while index < len(lines):
        line = lines[index]
        if depth == 0:
            type_match = TYPE_RE.match(line)
            trait_decl_match = TRAIT_DECL_RE.match(line)
            if type_match and type_match.group(2) == source_type:
                after_primary = True
            if type_match and type_match.group(2) in selected:
                name = type_match.group(2)
                start = attached_start(lines, index)
                end = item_end(lines, index)
                items.append(
                    {
                        "kind": "decl",
                        "name": name,
                        "start": start,
                        "end": end,
                        "text": "".join(lines[start:end]),
                        "prelude": not after_primary,
                        "source_owned_nested": owns_source_name(name),
                    }
                )
                index = end
                continue
            if trait_decl_match and trait_decl_match.group(1) in selected:
                start = attached_start(lines, index)
                end = item_end(lines, index)
                items.append(
                    {
                        "kind": "decl",
                        "name": trait_decl_match.group(1),
                        "start": start,
                        "end": end,
                        "text": "".join(lines[start:end]),
                        "prelude": not after_primary,
                        "source_owned_nested": owns_source_name(trait_decl_match.group(1)),
                    }
                )
                index = end
                continue

            alias_match = alias_match_at(lines, index, alias_spans)
            alias_target = (
                impl_target_name(alias_match.group(2)) if alias_match else None
            )
            if alias_match and (
                alias_match.group(1) in selected or alias_target in selected
            ):
                items.append(
                    {
                        "kind": "alias",
                        "name": alias_match.group(1),
                        "target": alias_target,
                        "start": index,
                        "end": item_end(lines, index),
                        "text": "".join(lines[index:item_end(lines, index)]),
                        "prelude": not after_primary,
                        "source_owned_nested": owns_source_name(alias_target),
                    }
                )
                index = item_end(lines, index)
                continue

            header = impl_header_text(lines, index)
            trait_match = TRAIT_IMPL_RE.match(header)
            if trait_match and (
                impl_target_name(trait_match.group(2)) in selected
                or retained_impl_owner(trait_match.group(2)) in selected
                or boxed_dyn_trait_target_name(trait_match.group(2)) in selected
                or trait_impl_name(trait_match.group(1)) in selected
                or (
                    (from_match := FROM_TRAIT_RE.match(trait_match.group(1).strip()))
                    and impl_target_name(from_match.group(1)) in selected
                )
                or (
                    is_boxed_trait_conversion(trait_match.group(1), trait_match.group(2))
                    and referenced_nominal_names(
                        ["".join(lines[index:item_end(lines, index)])], selected
                    )
                )
            ):
                raw_trait = trait_match.group(1).strip()
                raw_target = trait_match.group(2).strip()
                target_name = impl_target_name(raw_target)
                from_match = FROM_TRAIT_RE.match(raw_trait)
                source_owned_wrapper = impl_target_wraps_type(
                    raw_target, source_type, carrier_shadows
                ) or any(
                    impl_target_wraps_type(raw_target, owned_type, carrier_shadows)
                    for owned_type in source_owned_nested_types
                    if owns_source_name(owned_type)
                )
                source_owned_nested = (
                    owns_source_name(target_name)
                    or owns_source_name(trait_impl_name(raw_trait))
                    or (
                        from_match is not None
                        and owns_source_name(impl_target_name(from_match.group(1)))
                    )
                )
                if from_match and (
                    owns_source_name(impl_target_name(from_match.group(1)))
                    or owns_source_name(target_name)
                ):
                    depth += brace_delta(line)
                    index += 1
                    continue
                end = item_end(lines, index)
                items.append(
                    {
                        "kind": "trait_impl",
                        "name": target_name,
                        "target": raw_target,
                        "trait": trait_impl_name(raw_trait),
                        "trait_raw": raw_trait,
                        "start": index,
                        "end": end,
                        "text": "".join(lines[index:end]),
                        "prelude": not after_primary,
                        "source_owned_nested": source_owned_nested,
                        "source_owned_wrapper": source_owned_wrapper,
                        "retained_owner": retained_impl_owner(raw_target),
                    }
                )
                index = end
                continue

            inherent_match = inherent_impl_target_name(header)
            if inherent_match and inherent_match in selected:
                name = inherent_match
                end = item_end(lines, index)
                items.append(
                    {
                        "kind": "inherent_impl",
                        "name": name,
                        "start": index,
                        "end": end,
                        "text": "".join(lines[index:end]),
                        "prelude": not after_primary,
                        "source_owned_nested": owns_source_name(name),
                    }
                )
                index = end
                continue

        depth += brace_delta(line)
        index += 1
    return items


def select_catalog_items(items: list[dict], selected: set[str]) -> list[dict]:
    """Filter an all-name item catalog without reparsing the Rust module."""
    result = []
    for item in items:
        kind = item["kind"]
        include = item["name"] in selected
        if kind == "alias":
            include = include or item["target"] in selected
        elif kind == "trait_impl":
            include = include or item.get("trait") in selected
            include = include or item.get("retained_owner") in selected
            include = include or boxed_dyn_trait_target_name(
                item.get("target", "")
            ) in selected
            from_match = FROM_TRAIT_RE.match(item.get("trait_raw", ""))
            include = include or (
                from_match is not None
                and impl_target_name(from_match.group(1)) in selected
            )
            # The private adapter and the conversion that constructs it form
            # one ownership group; splitting them also changes tuple-field
            # constructor privacy when the adapter moves to crate root.
            include = include or (
                is_boxed_trait_conversion(item.get("trait_raw", ""), item.get("target", ""))
                and bool(referenced_nominal_names([item["text"]], selected))
            )
        if include:
            result.append(item)
    return result


def parse_shared_items_from_text(text: str, selected: set[str]) -> list[dict]:
    lines = rust_semicolon_assembly_lines(text)
    alias_spans = rust_type_alias_line_extents(lines)
    items = []
    depth = 0
    index = 0
    while index < len(lines):
        line = lines[index]
        if depth == 0:
            type_match = TYPE_RE.match(line)
            trait_decl_match = TRAIT_DECL_RE.match(line)
            if type_match and type_match.group(2) in selected:
                name = type_match.group(2)
                start = attached_start(lines, index)
                end = item_end(lines, index)
                items.append(
                    {
                        "kind": "decl",
                        "name": name,
                        "start": start,
                        "end": end,
                        "text": "".join(lines[start:end]),
                        "prelude": True,
                    }
                )
                index = end
                continue
            if trait_decl_match and trait_decl_match.group(1) in selected:
                start = attached_start(lines, index)
                end = item_end(lines, index)
                items.append(
                    {
                        "kind": "decl",
                        "name": trait_decl_match.group(1),
                        "start": start,
                        "end": end,
                        "text": "".join(lines[start:end]),
                        "prelude": True,
                    }
                )
                index = end
                continue

            alias_match = alias_match_at(lines, index, alias_spans)
            alias_target = (
                impl_target_name(alias_match.group(2)) if alias_match else None
            )
            if alias_match and (
                alias_match.group(1) in selected or alias_target in selected
            ):
                items.append(
                    {
                        "kind": "alias",
                        "name": alias_match.group(1),
                        "target": alias_target,
                        "start": index,
                        "end": item_end(lines, index),
                        "text": "".join(lines[index:item_end(lines, index)]),
                        "prelude": True,
                    }
                )
                index = item_end(lines, index)
                continue

            header = impl_header_text(lines, index)
            trait_match = TRAIT_IMPL_RE.match(header)
            if trait_match and (
                impl_target_name(trait_match.group(2)) in selected
                or retained_impl_owner(trait_match.group(2)) in selected
                or boxed_dyn_trait_target_name(trait_match.group(2)) in selected
                or trait_impl_name(trait_match.group(1)) in selected
                or (
                    (from_match := FROM_TRAIT_RE.match(trait_match.group(1).strip()))
                    and impl_target_name(from_match.group(1)) in selected
                )
            ):
                raw_trait = trait_match.group(1).strip()
                raw_target = trait_match.group(2).strip()
                target_name = impl_target_name(raw_target)
                end = item_end(lines, index)
                items.append(
                    {
                        "kind": "trait_impl",
                        "name": target_name,
                        "target": raw_target,
                        "trait": trait_impl_name(raw_trait),
                        "trait_raw": raw_trait,
                        "start": index,
                        "end": end,
                        "text": "".join(lines[index:end]),
                        "prelude": True,
                    }
                )
                index = end
                continue

            inherent_match = inherent_impl_target_name(header)
            if inherent_match and inherent_match in selected:
                name = inherent_match
                end = item_end(lines, index)
                items.append(
                    {
                        "kind": "inherent_impl",
                        "name": name,
                        "start": index,
                        "end": end,
                        "text": "".join(lines[index:end]),
                        "prelude": True,
                    }
                )
                index = end
                continue

        depth += brace_delta(line)
        index += 1
    return items


def parse_top_level_functions_from_text(text: str) -> list[dict]:
    lines = rust_semicolon_assembly_lines(text)
    items = []
    depth = 0
    index = 0
    while index < len(lines):
        line = lines[index]
        if depth == 0:
            fn_match = FN_RE.match(line)
            if fn_match:
                end = function_item_end(lines, index)
                items.append(
                    {
                        "kind": "function",
                        "name": fn_match.group(1),
                        "start": index,
                        "end": end,
                        "text": "".join(lines[index:end]),
                        "prelude": True,
                    }
                )
                index = end
                continue
        depth += brace_delta(line)
        index += 1
    return items


def parse_top_level_values_from_text(text: str) -> list[dict]:
    """Parse crate-level constants/statics, including multiline initializers."""
    lines = rust_semicolon_assembly_lines(text)
    items = []
    depth = 0
    index = 0
    while index < len(lines):
        line = lines[index]
        if depth == 0 and (value_match := TOP_LEVEL_VALUE_RE.match(line)):
            end = value_item_end(lines, index)
            items.append(
                {
                    "kind": "value",
                    "name": value_match.group(1),
                    "start": index,
                    "end": end,
                    "text": "".join(lines[index:end]),
                    "prelude": True,
                }
            )
            index = end
            continue
        depth += brace_delta(line)
        index += 1
    # std::thread_local! declares values as one atomic Rust item. Preserve
    # that item when its cells are dependencies of a promoted source body.
    for macro in top_level_macro_items(text):
        if macro["name"] not in {"std::thread_local", "thread_local"}:
            continue
        raw = macro["text"]
        opening, closing = raw.find("{"), raw.rfind("}")
        if opening < 0 or closing <= opening:
            continue
        for value in parse_top_level_values_from_text(raw[opening + 1:closing]):
            items.append({**macro, "kind": "value", "name": value["name"], "prelude": True})
    return items


@cache
def parse_top_level_functions(path: Path) -> list[dict]:
    return parse_top_level_functions_from_text(path.read_text())


@cache
def parse_top_level_values(path: Path) -> list[dict]:
    return parse_top_level_values_from_text(path.read_text())


@cache
def text_without_top_level_functions(path: Path) -> str:
    lines = rust_semicolon_assembly_lines(path.read_text())
    remove = [False] * len(lines)
    text = "".join(lines)
    for item in (
        parse_top_level_functions_from_text(text)
        + parse_top_level_values_from_text(text)
    ):
        for index in range(item["start"], item["end"]):
            remove[index] = True
    return "".join(line for index, line in enumerate(lines) if not remove[index])


def function_item_end(lines: list[str], start: int) -> int:
    depth = 0
    saw_body = False
    for index in range(start, len(lines)):
        if "{" in lines[index]:
            saw_body = True
        depth += brace_delta(lines[index])
        if saw_body and depth <= 0:
            return index + 1
        if not saw_body and ";" in lines[index]:
            return index + 1
    return len(lines)


def value_item_end(lines: list[str], start: int) -> int:
    # Array types/repeat expressions and nested blocks contain semicolons too.
    # Share the literal/comment-safe outer item scanner used for type aliases.
    return rust_semicolon_item_span(lines, start)[0] + 1


@cache
def identifier_names(text: str) -> frozenset[str]:
    """Pure lexical summary shared by identical support items across modules.

    Cache immutable text, not paths or the changing set of candidate names.
    Callers still apply their current candidate set and receive their own set.
    This deliberately retains the existing regex's conservative treatment of
    comments/string contents; it is not a new dependency-matching policy.
    """
    return frozenset(IDENTIFIER_RE.findall(text))


def referenced_function_names(text: str, candidate_names: set[str]) -> set[str]:
    # Scan the source once.  Compiling and searching one regex per candidate
    # made package assembly O(source bytes * facade names) and took many
    # minutes once a real corpus exposed hundreds of support functions. A
    # helper can be called normally, called with turbofish syntax, or passed
    # as a function value, so identifier intersection is the complete
    # dependency relation here.
    return candidate_names.intersection(identifier_names(text))


def referenced_nominal_names(texts: list[str], candidate_names: set[str]) -> set[str]:
    # Candidate nominal names are Rust identifiers, so tokenizing identifiers
    # is equivalent to the old per-name word-boundary searches while changing
    # the dependency-closure pass from O(bytes * candidates) to O(bytes).
    referenced = set()
    for text in texts:
        referenced.update(identifier_names(text))
    return candidate_names.intersection(referenced)


def top_level_function_dependency_closure(
    seed_texts: list[str], functions_by_name: dict[str, list[dict]]
) -> set[str]:
    candidate_names = set(functions_by_name)
    selected = set()
    pending_texts = list(seed_texts)
    while pending_texts:
        text = pending_texts.pop()
        for name in referenced_function_names(text, candidate_names):
            if name in selected:
                continue
            selected.add(name)
            pending_texts.extend(item["text"] for item in functions_by_name[name])
    return selected


def coherent_macro_texts(shared_names, definitions, invocations):
    """Include a moved coherence family's body before closing helper/type edges."""
    texts = []
    for name, variants in definitions.items():
        if invocations.get(name) and any(
            referenced_nominal_names([item["text"]], shared_names) for item in variants
        ):
            texts.extend(item["text"] for item in variants)
            texts.extend(item["text"] for item in invocations[name])
    return texts


def top_level_item_dependency_closure(
    seed_texts: list[str],
    functions_by_name: dict[str, list[dict]],
    values_by_name: dict[str, list[dict]],
) -> tuple[set[str], set[str]]:
    """Close dependencies across crate-level functions, constants and statics."""
    function_names = set(functions_by_name)
    value_names = set(values_by_name)
    selected_functions = set()
    selected_values = set()
    pending_texts = list(seed_texts)
    while pending_texts:
        text = pending_texts.pop()
        for name in referenced_function_names(text, function_names):
            if name in selected_functions:
                continue
            selected_functions.add(name)
            pending_texts.extend(item["text"] for item in functions_by_name[name])
        for name in referenced_nominal_names([text], value_names):
            if name in selected_values:
                continue
            selected_values.add(name)
            pending_texts.extend(item["text"] for item in values_by_name[name])
    return selected_functions, selected_values


def crate_visible_top_level_function(text: str) -> str:
    """Expose a moved private helper to sibling generated modules.

    Facade helpers start life in each generated module's prelude. Once the
    facade merger moves one to crate-root shared support, callers reside in a
    different Rust module, so preserving private visibility changes its
    meaning. `pub(crate)` is the narrow visibility that preserves the
    original package-wide generated-code contract.
    """
    if re.match(r"^\s*pub(?:\(crate\))?\s+", text):
        return text
    return re.sub(
        r"^(\s*)((?:const\s+)?fn\b)",
        r"\1pub(crate) \2",
        text,
        count=1,
    )


def crate_visible_top_level_value(text: str) -> str:
    if re.match(r"^\s*pub(?:\(crate\))?\s+", text):
        return text
    return re.sub(
        r"^(\s*)((?:const|static(?:\s+mut)?)\b)",
        r"\1pub(crate) \2",
        text,
        count=1,
    )


def crate_visible_top_level_type(text: str) -> str:
    """Expose a promoted private nominal helper to generated child modules."""
    if re.search(r"(?m)^\s*pub(?:\(crate\))?\s+(?:struct|enum|trait)\b", text):
        return text
    return re.sub(
        r"(?m)^(\s*)((?:struct|enum|trait)\b)",
        r"\1pub(crate) \2",
        text,
        count=1,
    )


def promote_existing_top_level_functions(path: Path, names: set[str]) -> None:
    if not names or not path.exists():
        return
    text = path.read_text()
    lines = rust_semicolon_assembly_lines(text)
    replacements = {
        item["start"]: (item["end"], crate_visible_top_level_function(item["text"]))
        for item in parse_top_level_functions_from_text(text)
        if item["name"] in names
    }
    if not replacements:
        return
    output = []
    index = 0
    while index < len(lines):
        replacement = replacements.get(index)
        if replacement is None:
            output.append(lines[index])
            index += 1
            continue
        end, replacement_text = replacement
        output.append(replacement_text)
        index = end
    path.write_text("".join(output))


def remove_shared_items(path: Path, items: list[dict]) -> None:
    if not items or not path.exists():
        return
    lines = rust_semicolon_assembly_lines(path.read_text())
    remove = [False] * len(lines)
    for item in items:
        for index in range(item["start"], item["end"]):
            remove[index] = True
    path.write_text("".join(line for index, line in enumerate(lines) if not remove[index]))


def remove_duplicate_source_owned_nested_stubs(path: Path) -> None:
    last_decl_start_by_name = duplicate_source_owned_nested_last_decl_starts(path)
    if not last_decl_start_by_name:
        return

    source_type = source_type_for(path)
    lines = rust_semicolon_assembly_lines(path.read_text())
    remove = [False] * len(lines)
    depth = 0
    index = 0
    while index < len(lines):
        line = lines[index]
        if depth == 0:
            type_match = TYPE_RE.match(line)
            if type_match and type_match.group(2) == source_type:
                break
            name = None
            start = index
            if type_match:
                name = type_match.group(2)
                start = attached_start(lines, index)
            else:
                inherent_match = inherent_impl_target_name(impl_header_text(lines, index))
                if inherent_match:
                    name = inherent_match
            if name in last_decl_start_by_name and start < last_decl_start_by_name[name]:
                end = item_end(lines, index)
                for remove_index in range(start, end):
                    remove[remove_index] = True
                index = end
                continue
        depth += brace_delta(line)
        index += 1

    path.write_text("".join(line for line_index, line in enumerate(lines) if not remove[line_index]))


def remove_cross_module_source_owned_stubs(
    path: Path,
    globally_source_owned_names: set[str],
    locally_source_owned_names: set[str],
) -> None:
    """Remove facade shadows of concrete source declarations owned elsewhere.

    A package-private top-level Java declaration is emitted after its file's
    primary declaration. Other translated files can still synthesize a
    prelude facade for that same nominal type. Leaving that facade module-local
    shadows the crate-visible concrete source type (and therefore hides its
    constructors and real methods) even though no Rust coherence conflict is
    reported. Source ownership is package-wide, so strip every prelude item
    for the identity outside the module that owns the concrete declaration.
    """
    names = globally_source_owned_names - locally_source_owned_names
    if not names or not path.exists():
        return
    lines = rust_semicolon_assembly_lines(path.read_text())
    remove = [False] * len(lines)
    for item in parse_items(path, names, locally_source_owned_names):
        if item["name"] not in names or not item.get("prelude", False):
            continue
        for index in range(item["start"], item["end"]):
            remove[index] = True
    path.write_text("".join(line for index, line in enumerate(lines) if not remove[index]))


def remove_duplicate_inherent_methods(path: Path) -> None:
    lines = rust_semicolon_assembly_lines(path.read_text())
    remove = [False] * len(lines)
    depth = 0
    index = 0
    while index < len(lines):
        line = lines[index]
        if depth == 0 and (
            impl_match := inherent_impl_target_name(impl_header_text(lines, index))
        ):
            impl_end = item_end(lines, index)
            methods_by_name = defaultdict(list)
            inner = index + 1
            while inner < max(index + 1, impl_end - 1):
                fn_match = FN_RE.match(lines[inner])
                if not fn_match:
                    inner += 1
                    continue
                method_start = inner
                method_end = item_end(lines, inner)
                methods_by_name[fn_match.group(1)].append(
                    {
                        "name": fn_match.group(1),
                        "start": method_start,
                        "end": method_end,
                        "text": "".join(lines[method_start:method_end]).strip(),
                    }
                )
                inner = method_end
            for methods in methods_by_name.values():
                unique_texts = []
                seen = set()
                for method in methods:
                    if method["text"] not in seen:
                        unique_texts.append(method["text"])
                        seen.add(method["text"])
                if len(unique_texts) <= 1:
                    continue
                keep_text = best_method_variant(methods[0]["name"], unique_texts, set())
                kept = False
                for method in methods:
                    if method["text"] == keep_text and not kept:
                        kept = True
                        continue
                    for remove_index in range(method["start"], method["end"]):
                        remove[remove_index] = True
            index = impl_end
            continue
        depth += brace_delta(line)
        index += 1
    if any(remove):
        path.write_text("".join(line for line_index, line in enumerate(lines) if not remove[line_index]))


@cache
def extract_methods(impl_text: str) -> tuple[tuple[str, str], ...]:
    lines = rust_semicolon_assembly_lines(impl_text)
    methods = []
    index = 1
    while index < max(1, len(lines) - 1):
        line = lines[index]
        match = FN_RE.match(line)
        if not match:
            index += 1
            continue
        start = index
        depth = 0
        saw_body = False
        while index < len(lines) - 1:
            depth += brace_delta(lines[index])
            index += 1
            if "{" in lines[index - 1]:
                saw_body = True
            if saw_body and depth <= 0:
                break
            if not saw_body and ";" in lines[index - 1]:
                break
        if saw_body:
            methods.append((match.group(1), "".join(lines[start:index]).strip()))
    return tuple(methods)


@cache
def extract_trait_methods(trait_text: str) -> tuple[tuple[str, str], ...]:
    lines = rust_semicolon_assembly_lines(trait_text)
    methods = []
    index = 1
    while index < max(1, len(lines) - 1):
        line = lines[index]
        match = FN_RE.match(line)
        if not match:
            index += 1
            continue
        start = index
        if "{" in line:
            depth = brace_delta(line)
            index += 1
            while index < len(lines) - 1 and depth > 0:
                depth += brace_delta(lines[index])
                index += 1
            methods.append((match.group(1), "".join(lines[start:index]).strip()))
            continue
        while index < len(lines) - 1:
            if ";" in lines[index]:
                index += 1
                break
            index += 1
        methods.append((match.group(1), "".join(lines[start:index]).strip()))
    return tuple(methods)


def merge_trait_declarations(name: str, declarations: list[str]) -> str:
    unique_decls = []
    seen_decls = set()
    for text in declarations:
        if text not in seen_decls:
            unique_decls.append(text)
            seen_decls.add(text)
    if len(unique_decls) <= 1:
        return unique_decls[0]

    contracts = [text for text in unique_decls if has_associated_definitions(text)]
    if contracts:
        # An associated ABI cannot be reconstructed from methods alone, nor
        # safely widened with methods from an independently specialized trait.
        return preferred_decl_variant(contracts)[0]

    methods_by_name = defaultdict(list)
    for text in unique_decls:
        for method_name, method_text in extract_trait_methods(text):
            methods_by_name[method_name].append(method_text)
    if not methods_by_name:
        return unique_decls[0]

    header = unique_decls[0].split("{", 1)[0].rstrip()
    lines = [f"{header} {{"]
    for method_name in sorted(methods_by_name):
        variants = []
        seen_methods = set()
        for text in methods_by_name[method_name]:
            if text not in seen_methods:
                variants.append(text)
                seen_methods.add(text)
        selected_method = sorted(variants)[0]
        lines.append("    " + selected_method.replace("\n", "\n    ").rstrip())
    lines.append("}")
    return "\n".join(lines)


@cache
def extract_consts(impl_text: str) -> tuple[tuple[str, str], ...]:
    body = impl_text.split("{", 1)[1].rsplit("}", 1)[0]
    lines = body.splitlines(keepends=True)
    consts = []
    depths = (0, 0, 0)
    pending = None
    for index, line in enumerate(lines):
        if depths == (0, 0, 0) and pending is None:
            match = CONST_RE.match(line)
            if match:
                pending = (match.group(1), attached_outer_item_start(lines, index))
        depths, ends = rust_delimiter_scan(line, depths)
        if pending is not None and ends:
            name, start = pending
            consts.append((name, ("".join(lines[start:index]) + line[:ends[0] + 1]).strip()))
            pending = None
    return tuple(consts)


def normalize_const_for_impl_target(
    impl_target: str, const_text: str, alias_targets: dict[str, str]
) -> str:
    match = re.match(
        r"^((?:pub(?:\([^)]*\))?\s+)?const\s+[A-Za-z_][A-Za-z0-9_]*\s*:\s*)"
        r"([A-Za-z_][A-Za-z0-9_]*)"
        r"(\s*=\s*)"
        r"([A-Za-z_][A-Za-z0-9_]*)"
        r"(\s*;)$",
        const_text,
    )
    if not match:
        return const_text
    prefix, const_type, equals, value, suffix = match.groups()
    if value == const_type and alias_targets.get(value) == impl_target:
        return f"{prefix}{const_type}{equals}{impl_target}{suffix}"
    return const_text


def builtin_inherent_consts(name: str) -> list[tuple[str, str]]:
    if name != "Level":
        return []
    return [
        ("DEBUG", "pub const DEBUG: Level = Level;"),
        ("ERROR", "pub const ERROR: Level = Level;"),
        ("INFO", "pub const INFO: Level = Level;"),
        ("SEVERE", "pub const SEVERE: Level = Level;"),
        ("WARNING", "pub const WARNING: Level = Level;"),
    ]


def builtin_from_impls(selected: set[str]) -> list[tuple[str, str, str]]:
    stream_sources_by_target = {
        "InputStream": [
            "BufferedInputStream",
            "ByteArrayInputStream",
            "DataInputStream",
            "FileInputStream",
            "FilterInputStream",
            "GZIPInputStream",
            "JavaIoInputStream",
            "ObjectInputStream",
            "PushbackInputStream",
            "SequenceInputStream",
        ],
        "OutputStream": [
            "BufferedOutputStream",
            "ByteArrayOutputStream",
            "DataOutputStream",
            "FileOutputStream",
            "FilterOutputStream",
            "GZIPOutputStream",
            "ObjectOutputStream",
            "PrintStream",
            "ZipOutputStream",
        ],
    }
    impls = []
    for to_name, from_names in stream_sources_by_target.items():
        if to_name not in selected:
            continue
        for from_name in from_names:
            if from_name in selected:
                impls.append(
                    (
                        from_name,
                        to_name,
                        f"impl From<{from_name}> for {to_name} {{\n"
                        f"    fn from(_value: {from_name}) -> Self {{ Default::default() }}\n"
                        f"}}",
                    )
                )
    return impls


def method_return_type(method_text: str) -> str:
    first_line = method_text.splitlines()[0] if method_text.splitlines() else method_text
    if " -> " not in first_line:
        return ""
    return first_line.split(" -> ", 1)[1].split(" {", 1)[0].strip()


def method_signature_text(method_text: str) -> str:
    before_body = method_text.split(" {", 1)[0]
    return " ".join(line.strip() for line in before_body.splitlines())


def method_abi_signature(method_text: str) -> str:
    """Canonical method declaration/implementation ABI without its body."""
    return method_signature_text(method_text).rstrip(";").strip()


def comma_separated_arity(text: str) -> int:
    if not text.strip():
        return 0
    depth = 0
    count = 1
    state = "code"
    index = 0
    while index < len(text):
        ch = text[index]
        next_ch = text[index + 1] if index + 1 < len(text) else ""
        if state == "string":
            if ch == "\\":
                index += 2
                continue
            if ch == '"':
                state = "code"
        elif state == "char":
            if ch == "\\":
                index += 2
                continue
            if ch == "'":
                state = "code"
        elif ch == '"':
            state = "string"
        elif ch == "'":
            state = "char"
        elif ch in "([{<":
            depth += 1
        elif ch in ")]}>":
            depth = max(0, depth - 1)
        elif ch == "," and depth == 0:
            count += 1
        index += 1
    return count


def method_parameter_count(method_text: str) -> int | None:
    signature = method_signature_text(method_text)
    open_paren = signature.find("(")
    if open_paren < 0:
        return None
    depth = 0
    for index in range(open_paren, len(signature)):
        if signature[index] == "(":
            depth += 1
        elif signature[index] == ")":
            depth -= 1
            if depth == 0:
                return comma_separated_arity(signature[open_paren + 1 : index])
    return None


def method_receiver_kind(method_text: str) -> str:
    signature = method_signature_text(method_text)
    open_paren = signature.find("(")
    close_paren = signature.find(")", open_paren + 1)
    if open_paren < 0 or close_paren < 0:
        return "unknown"
    first_arg = signature[open_paren + 1 : close_paren].split(",", 1)[0].strip()
    if first_arg == "&mut self":
        return "mut_self"
    if first_arg == "&self":
        return "self"
    if first_arg == "self":
        return "owned_self"
    return "static"


def method_call_arity(method_text: str) -> int | None:
    count = method_parameter_count(method_text)
    if count is None:
        return None
    return count - 1 if method_receiver_kind(method_text) != "static" else count


def weak_method_variant(method_text: str) -> bool:
    return_type = method_return_type(method_text)
    first_line = method_text.splitlines()[0] if method_text.splitlines() else method_text
    defaulted_generic_returns = {
        match.group(1)
        for match in re.finditer(
            r"(?:<|,)\s*([A-Za-z_][A-Za-z0-9_]*)\s*:\s*Default\b",
            first_line,
        )
    }
    return (
        "<R: Default" in first_line
        or return_type in defaulted_generic_returns
        or return_type == "R"
        or return_type == "()"
        or return_type == "Box<dyn std::any::Any>"
    )


def method_generic_bound_count(method_text: str) -> int:
    """Count explicit generic bounds on the method itself.

    Duplicate generated facades can expose the same forwarding body with a
    summary-only bound set and with the complete source/inferred bound set.
    The forwarding method must retain the latter or its calls into concrete
    payloads are ill-typed. Colons introduce a first bound and plus signs add
    further bounds; Rust path separators are outside the method-generic head.
    """
    signature = method_signature_text(method_text)
    fn_match = re.search(r"\bfn\s+[A-Za-z_][A-Za-z0-9_]*\s*<", signature)
    if not fn_match:
        return 0
    start = signature.find("<", fn_match.start())
    depth = 0
    for index in range(start, len(signature)):
        ch = signature[index]
        if ch == "<":
            depth += 1
        elif ch == ">":
            depth -= 1
            if depth == 0:
                generic_head = signature[start + 1 : index]
                generic_head = generic_head.replace("::", "")
                return generic_head.count(":") + generic_head.count("+")
    return 0


def method_receiver_preference_rank(method_text: str, preferred_receiver_kinds: set[str]) -> int:
    receiver = method_receiver_kind(method_text)
    if receiver in preferred_receiver_kinds:
        return 0
    if preferred_receiver_kinds:
        return 1
    return 0


def default_receiver_rank(method_name: str, method_text: str) -> int:
    receiver = method_receiver_kind(method_text)
    if method_name == "to_string" and receiver == "static":
        return 0
    if method_name in {"new_builder", "get_instance"} and receiver == "static":
        return 0
    if receiver == "static":
        return 2
    return 1


def merge_additive_runtime_registries(variants: list[str]) -> str | None:
    """Union explicitly registered, single-line typed arms, never arbitrary guards.

    A selected crate-wide impl must retain registrations discovered in every
    source module. Prefix/suffix equality protects the common ABI and fallback;
    incompatible producers fail visibly instead of dropping one registry.
    """
    def registration_key(line):
        guard = re.match(
            r"\s*if\s+(?:let\s+Some\(\w+\)\s*=\s*(?P<downcast>\w+)\.downcast_ref|(?P<test>\w+)\.is)::<",
            line,
        )
        if guard is None:
            raise ValueError("additive runtime registrations require a positive typed downcast or is guard")
        masked = next(rust_code_mask_lines([line]))
        depth, type_end = 1, None
        for index in range(guard.end(), len(masked)):
            if masked[index] == '<':
                depth += 1
            elif masked[index] == '>' and masked[index - 1] != '-':
                depth -= 1
                if depth == 0:
                    type_end = index
                    break
        tail = re.match(r"\s*\(\)\s*\{", masked[type_end + 1:]) if type_end is not None else None
        if tail is None or not masked[guard.end():type_end].strip():
            raise ValueError("additive runtime registrations require a complete typed guard")
        opening = type_end + tail.end()
        depth, closing = 0, None
        for index in range(opening, len(masked)):
            if masked[index] == '{':
                depth += 1
            elif masked[index] == '}':
                depth -= 1
                if depth == 0:
                    closing = index
                    break
        delimiters, _ = rust_delimiter_scan(masked, (0, 0, 0))
        if closing is None or masked[closing + 1:].strip() or delimiters != (0, 0, 0):
            raise ValueError("additive runtime registrations must be complete single-line typed arms")
        return (guard.group('downcast') or guard.group('test'),
                re.sub(r"\s+", "", line[guard.end():type_end]))
    pattern = re.compile(
        r"(?m)^[ \t]*// java2rust: additive-registry-begin ([A-Za-z_][A-Za-z0-9_]*)\n"
        r"(.*?)"
        r"^[ \t]*// java2rust: additive-registry-end \1$",
        re.DOTALL,
    )
    matches = [list(pattern.finditer(text)) for text in variants]
    if not any(matches):
        return None
    if any(len(items) != 1 for items in matches):
        raise ValueError("incompatible additive runtime registry boundaries")
    templates = []
    entries = set()
    entries_by_type = {}
    for text, [match] in zip(variants, matches):
        templates.append(text[:match.start(2)] + "__JAVA_RUNTIME_REGISTRY__\n" + text[match.end(2):])
        for line in match.group(2).splitlines():
            if not line.strip():
                continue
            key = registration_key(line)
            if key in entries_by_type and entries_by_type[key] != line:
                raise ValueError(f"incompatible additive runtime registration for {key[1]}")
            entries_by_type[key] = line
            entries.add(line)
    if len(set(templates)) != 1:
        raise ValueError("incompatible additive runtime registry ABI or fallback")
    return templates[0].replace("__JAVA_RUNTIME_REGISTRY__\n", "\n".join(sorted(entries)) + "\n")


def merge_public_method_catalogues(variants: list[str]) -> str:
    """Keep the original binary owner of each producer-certified lookup row."""
    boundary = re.compile(
        r"(?ms)^[ \t]*// java2rust: public-method-catalogue-begin\n"
        r"(.*?)^[ \t]*// java2rust: public-method-catalogue-end$"
    )
    row_pattern = re.compile(
        r'\s*(?P<owner>"[^"\\]+") => (?:'
        r'Some\(JavaNativePublicMethodLookup::Absent\)|'
        r'\{ static METHOD: JavaNativePublicMethod = JavaNativePublicMethod \{ '
        r'binary: (?P=owner), .+ Some\(JavaNativePublicMethodLookup::Found\(&METHOD\)\) \}),'
    )
    template = None
    placeholder = "__JAVA_PUBLIC_METHOD_CATALOGUE_ROWS__\n"
    entries = {}
    for variant in variants:
        boundaries = list(boundary.finditer(variant))
        if len(boundaries) != 1:
            raise ValueError("invalid Native public method catalogue boundary")
        body = boundaries[0]
        current = variant[:body.start(1)] + placeholder + variant[body.end(1):]
        if template is not None and current != template:
            raise ValueError("incompatible Native public method catalogue ABI")
        template = current
        for line in body.group(1).splitlines():
            row = row_pattern.fullmatch(line)
            if row is None:
                raise ValueError(f"invalid Native public method catalogue row: {line}")
            owner = row.group("owner")
            if owner in entries and entries[owner] != line:
                raise ValueError(f"conflicting Native public method lookup row for {owner}")
            entries[owner] = line
    return template.replace(placeholder, "\n".join(entries[key] for key in sorted(entries)) + "\n")


def best_method_variant(
    method_name: str,
    variants: list[str],
    preferred_receiver_kinds: set[str],
    preferred_arities: set[int] | None = None,
    representation_family_variants: set[str] | None = None,
) -> str:
    merged_registry = merge_additive_runtime_registries(variants)
    if merged_registry is not None:
        return merged_registry
    preferred_arities = preferred_arities or set()
    representation_family_variants = representation_family_variants or set()
    return sorted(
        variants,
        key=lambda text: (
            method_call_arity(text) not in preferred_arities
            if preferred_arities
            else False,
            method_receiver_preference_rank(text, preferred_receiver_kinds),
            default_receiver_rank(method_name, text),
            text not in representation_family_variants
            if representation_family_variants
            else False,
            weak_method_variant(text),
            -method_generic_bound_count(text),
            method_return_type(text) == "",
            text,
        ),
    )[0]


def call_argument_count(text: str, open_paren: int) -> int | None:
    depth = 0
    state = "code"
    index = open_paren
    while index < len(text):
        ch = text[index]
        if state == "string":
            if ch == "\\":
                index += 2
                continue
            if ch == '"':
                state = "code"
        elif state == "char":
            if ch == "\\":
                index += 2
                continue
            if ch == "'":
                state = "code"
        elif ch == '"':
            state = "string"
        elif ch == "'":
            state = "char"
        elif ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
            if depth == 0:
                return comma_separated_arity(text[open_paren + 1 : index])
        index += 1
    return None


def method_call_arity_preferences(
    rust_paths: list[Path],
    selected: set[str],
    alias_targets: dict[str, str],
    item_catalogs: dict[Path, list[dict]] | None = None,
) -> dict[tuple[str, str], set[int]]:
    preferences = defaultdict(set)
    names_by_target = defaultdict(set)
    for name in selected:
        names_by_target[name].add(name)
    for alias, target in alias_targets.items():
        names_by_target[target].add(alias)
    path_texts = [path.read_text() for path in rust_paths]
    parsed_items = []
    for path in rust_paths:
        parsed_items.extend(
            select_catalog_items(item_catalogs[path], selected)
            if item_catalogs is not None
            else parse_items(path, selected)
        )
    method_names_by_target = defaultdict(set)
    for item in parsed_items:
        if item["kind"] == "inherent_impl":
            for method_name, _ in extract_methods(item["text"]):
                method_names_by_target[item["name"]].add(method_name)
    target_by_surface = {
        surface: target for target, surfaces in names_by_target.items() for surface in surfaces
    }
    static_call_re = re.compile(
        r"\b([A-Za-z_][A-Za-z0-9_]*)\s*::\s*([A-Za-z_][A-Za-z0-9_]*)\s*\("
    )
    for text in path_texts:
        for match in static_call_re.finditer(text):
            type_name, method_name = match.groups()
            target = target_by_surface.get(type_name)
            if target is None or method_name not in method_names_by_target.get(type_name, set()):
                continue
            arity = call_argument_count(text, match.end() - 1)
            if arity is not None:
                preferences[(target, method_name)].add(arity)
    return preferences


def method_call_receiver_preferences(
    rust_paths: list[Path],
    selected: set[str],
    alias_targets: dict[str, str],
    item_catalogs: dict[Path, list[dict]] | None = None,
) -> dict[tuple[str, str], set[str]]:
    preferences = defaultdict(set)
    names_by_target = defaultdict(set)
    for name in selected:
        names_by_target[name].add(name)
    for alias, target in alias_targets.items():
        names_by_target[target].add(alias)
    path_texts = [path.read_text() for path in rust_paths]
    parsed_items = []
    for path in rust_paths:
        parsed_items.extend(
            select_catalog_items(item_catalogs[path], selected)
            if item_catalogs is not None
            else parse_items(path, selected)
        )
    method_names_by_target = defaultdict(set)
    for item in parsed_items:
        if item["kind"] == "inherent_impl":
            for method_name, _ in extract_methods(item["text"]):
                method_names_by_target[item["name"]].add(method_name)
    target_by_surface = {
        surface: target for target, surfaces in names_by_target.items() for surface in surfaces
    }
    static_calls = set()
    instance_methods = set()
    static_call_re = re.compile(
        r"\b([A-Za-z_][A-Za-z0-9_]*)\s*::\s*([A-Za-z_][A-Za-z0-9_]*)\s*(?:<|\()"
    )
    instance_call_re = re.compile(r"\.\s*([A-Za-z_][A-Za-z0-9_]*)\s*(?:<|\()")
    for text in path_texts:
        static_calls.update(static_call_re.findall(text))
        instance_methods.update(instance_call_re.findall(text))
    for type_name, method_names in method_names_by_target.items():
        target = target_by_surface.get(type_name)
        if target is None:
            continue
        for method_name in method_names:
            if (type_name, method_name) in static_calls:
                preferences[(target, method_name)].add("static")
            if method_name in instance_methods:
                preferences[(target, method_name)].update(
                    {"self", "mut_self", "owned_self"}
                )
    return preferences


def remove_items(
    path: Path,
    items: list[dict],
    removal_only_names: set[str],
    keep_last_prelude_names: set[str],
    shared_identity_names: set[str],
) -> None:
    lines = rust_semicolon_assembly_lines(path.read_text())
    remove = [False] * len(lines)
    last_prelude_start_by_name = {
        item["name"]: item["start"]
        for item in items
        if item["name"] in keep_last_prelude_names and item.get("prelude", False)
    }
    for item in items:
        if item.get("source_owned_wrapper"):
            continue
        if item.get("source_owned_nested") and item["name"] not in shared_identity_names:
            continue
        if item["name"] in removal_only_names and not item.get("prelude", False):
            continue
        if (
            item["name"] in keep_last_prelude_names
            and item.get("prelude", False)
            and item["start"] == last_prelude_start_by_name.get(item["name"])
        ):
            continue
        for index in range(item["start"], item["end"]):
            remove[index] = True
    path.write_text("".join(line for index, line in enumerate(lines) if not remove[index]))



def remove_repeated_shared_aliases(
    path: Path, shared_alias_text: dict[str, str], source_owned_names: set[str] | None,
) -> None:
    repeated_aliases = [
        item
        for item in parse_items(path, set(shared_alias_text), source_owned_names)
        if item["kind"] == "alias"
        and item.get("prelude", False)
        and not item.get("source_owned_nested", False)
        and item["text"].strip() == shared_alias_text.get(item["name"])
    ]
    remove_items(path, repeated_aliases, set(), set(), set(shared_alias_text))


def restore_source_owned_wrapper_impls(
    generated_path: Path,
    merge_input_path: Path,
) -> None:
    """Restore source-owned Rc/Arc trait impls removed by an earlier pass.

    Package assembly deliberately keeps a raw pre-strip snapshot. An early
    support-deduplication pass can only see the filename's primary source type
    and may therefore remove `impl Trait for Rc<SecondarySource>` when `Trait`
    is shared. The merger has structural ownership information for every
    source declaration in the file, so recover those coherence impls here and
    leave ordinary shared-facade wrappers to the normal promotion logic.
    """
    if not merge_input_path.exists() or not generated_path.exists():
        return
    source_type = source_type_for(merge_input_path)
    source_owned = prelude_source_owned_nested_types(merge_input_path)
    lines = rust_semicolon_assembly_lines(merge_input_path.read_text())
    carrier_shadows = carrier_shadow_names("".join(lines))
    wrappers = []
    depth = 0
    index = 0
    while index < len(lines):
        line = lines[index]
        if depth == 0:
            trait_match = TRAIT_IMPL_RE.match(impl_header_text(lines, index))
            if trait_match:
                raw_target = trait_match.group(2).strip()
                if impl_target_wraps_type(raw_target, source_type, carrier_shadows) or any(
                    impl_target_wraps_type(raw_target, owned_type, carrier_shadows)
                    for owned_type in source_owned
                ):
                    end = item_end(lines, index)
                    wrappers.append("".join(lines[index:end]).strip())
                    index = end
                    continue
        depth += brace_delta(line)
        index += 1
    if not wrappers:
        return
    rendered = generated_path.read_text()
    missing = [wrapper for wrapper in wrappers if wrapper and wrapper not in rendered]
    if missing:
        generated_path.write_text(
            rendered.rstrip() + "\n\n" + "\n\n".join(missing) + "\n"
        )


def box_self_recursive_fields(name: str, text: str) -> str:
    field_ty = re.escape(name)
    direct_self_field = re.compile(
        rf"(?m)^(\s*pub\s+[A-Za-z_][A-Za-z0-9_]*\s*:\s*){field_ty}(\s*,\s*)$"
    )
    return direct_self_field.sub(rf"\1Box<{name}>\2", text)


def item_targets_name(item_name: str, target_name: str, alias_targets: dict[str, str]) -> bool:
    # Aliases do not create a second nominal type. Follow the same owner
    # graph for inherent and trait impls, including chains with no methods.
    seen = set()
    while item_name not in seen:
        if item_name == target_name:
            return True
        seen.add(item_name)
        item_name = alias_targets.get(item_name)
        if item_name is None:
            break
    return False


def resolved_inherent_impl_header(
    item_name: str, header: str, target_name: str, alias_declarations: dict[str, str]
) -> str:
    if item_name == target_name:
        return header
    declaration = alias_declarations.get(item_name)
    if declaration is None:
        return header
    return expand_inherent_impl_alias(header, declaration) or header


def derived_traits_for_decl(text: str) -> set[str]:
    traits = set()
    for match in re.finditer(r"#\[derive\(([^)]*)\)\]", text):
        for trait in match.group(1).split(","):
            trait = trait.strip()
            if trait:
                traits.add(trait)
    return traits


def trait_is_derived_by_decl(trait_name: str, derived_traits: set[str]) -> bool:
    short_name = trait_name.rsplit("::", 1)[-1]
    return trait_name in derived_traits or short_name in derived_traits


def preferred_decl_variant(variants: list[str]) -> tuple[str, str]:
    for text in variants:
        if re.search(r"(?m)^\s*pub\s+enum\s+", text):
            return text, "enum"
    for text in variants:
        if TRAIT_DECL_RE.search(text):
            # A source-summary interface is authoritative semantic evidence.
            # Other units that do not directly exercise the interface can
            # synthesize an opaque struct with the same name; selecting that
            # fallback makes every `dyn Interface` and generic bound invalid.
            return text, "source-interface-trait"
    scored = [(declaration_information_score(text), index, text) for index, text in enumerate(variants)]
    score, _, selected = max(scored, key=lambda item: (item[0], -item[1]))
    return selected, "most-informative" if score > 0 else "first"


def declaration_information_score(text: str) -> int:
    """Prefer declarations that retain representational state over opaque stubs."""
    struct = re.search(
        r"(?s)\bpub\s+struct\s+[A-Za-z_][A-Za-z0-9_]*(?:\s*<[^;{]+>)?\s*(.*)$",
        text.strip(),
    )
    if not struct:
        return 0
    tail = struct.group(1).lstrip()
    if tail.startswith(";"):
        return 1
    if tail.startswith("("):
        return 2 + tail.count(",")
    if tail.startswith("{"):
        body = tail[1 : tail.rfind("}") if "}" in tail else len(tail)]
        fields = len(re.findall(r"(?m)^\s*(?:pub\s+)?[A-Za-z_][A-Za-z0-9_]*\s*:", body))
        return 3 + fields
    return 0


def preferred_trait_impl_variant(variants: list[str]) -> tuple[str, str]:
    merged_registry = merge_additive_runtime_registries(variants)
    if merged_registry is not None:
        return merged_registry, "merged runtime registrations"
    for text in variants:
        if 'write!(f, "")' not in text and "Default::default()" not in text:
            return text, "non-empty"
    return variants[0], "first"


def split_top_level_commas(text: str) -> list[str]:
    parts = []
    start = 0
    depth = 0
    for index, ch in enumerate(text):
        if ch == "<":
            depth += 1
        elif ch == ">":
            depth = max(0, depth - 1)
        elif ch == "," and depth == 0:
            parts.append(text[start:index].strip())
            start = index + 1
    tail = text[start:].strip()
    if tail:
        parts.append(tail)
    return parts


def generic_arg_name(param: str) -> str:
    param = param.strip()
    if not param:
        return ""
    if param.startswith("const "):
        param = param[len("const ") :].strip()
    return re.split(r"\s*[:=]\s*", param, maxsplit=1)[0].strip()


def inherent_impl_header_for_decl(name: str, decl_text: str, selected_decl_is_trait: bool) -> str:
    if selected_decl_is_trait:
        return f"impl dyn {name}"
    generic_match = re.search(
        rf"(?m)^\s*pub\s+(?:struct|enum)\s+{re.escape(name)}\s*<([^>{{}}]*)>",
        decl_text,
    )
    if not generic_match:
        return f"impl {name}"
    impl_generics = generic_match.group(1).strip()
    generic_args = [
        arg
        for arg in (generic_arg_name(param) for param in split_top_level_commas(impl_generics))
        if arg
    ]
    if not generic_args:
        return f"impl {name}"
    # Defaults belong on a type declaration, never on an `impl` generic
    # parameter list.  Rebuilding an inherent impl from
    # `pub struct Comparator<T = Box<dyn Any>>` previously emitted the invalid
    # `impl<T = Box<dyn Any>> Comparator<T>`.
    return f"impl<{', '.join(generic_args)}> {name}<{', '.join(generic_args)}>"


def simple_rust_type_name(name: str) -> bool:
    return bool(re.match(r"^[A-Za-z_][A-Za-z0-9_]*$", name))


def trait_impl_target_can_be_emitted_without_decl(
    target_name: str, impl_text: str
) -> bool:
    return (
        impl_text.lstrip().startswith("impl<")
        or target_name.startswith("Box<")
        or target_name.startswith("Option<")
        or target_name.startswith("Result<")
        or target_name.startswith("Vec<")
        or "::" in target_name
        or target_name.startswith("&")
        or target_name.startswith(("[", "("))
        or target_name
        in {
            "bool",
            "char",
            "f32",
            "f64",
            "i8",
            "i16",
            "i32",
            "i64",
            "isize",
            "str",
            "String",
            "u8",
            "u16",
            "u32",
            "u64",
            "usize",
        }
    )


def read_existing_shared_types(path: Path) -> set[str]:
    if not path.exists():
        return set()
    return {
        line.strip()
        for line in path.read_text().splitlines()
        if line.strip()
    }


def local_reexported_type_declarations_from_text(text: str) -> dict[str, str]:
    """Resolve simple root reexports of actual inline-module nominal types.

    A pub use is a real owner binding, not an invitation to restore an opaque
    declaration with the same name. External/unknown imports supply no proof.
    """
    from rust_item_utils import rust_structural_brace_lines
    lines = rust_semicolon_assembly_lines(text)
    counts = list(rust_structural_brace_lines(lines))
    modules, exports = {}, []
    depth = 0
    for index, (line, (opened, closed)) in enumerate(zip(lines, counts)):
        if depth == 0:
            module = re.match(r"^\s*(?:pub(?:\(crate\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{", line)
            if module:
                end = index + 1; nested = opened - closed
                while nested > 0 and end < len(lines):
                    nested += counts[end][0] - counts[end][1]; end += 1
                modules[module.group(1)] = ''.join(lines[index + 1:end - 1])
            exported = re.match(r"^\s*pub\s+use\s+([A-Za-z_][A-Za-z0-9_]*)::([A-Za-z_][A-Za-z0-9_]*)(?:\s+as\s+([A-Za-z_][A-Za-z0-9_]*))?\s*;", line)
            if exported: exports.append((*exported.groups(), line.strip()))
        depth += opened - closed
    declarations = {}
    for module, original, alias, declaration in exports:
        body = modules.get(module)
        if body is not None and original in exported_type_names_from_text(body):
            declarations[alias or original] = declaration
    return declarations


def local_reexported_type_names_from_text(text: str) -> set[str]:
    return set(local_reexported_type_declarations_from_text(text))


def exported_type_declarations_from_text(text: str) -> list[tuple[int, str]]:
    """Public nominal declarations in source order at the module root."""
    from rust_item_utils import rust_structural_brace_lines
    declarations = []
    lines = rust_semicolon_assembly_lines(text)
    depth = 0
    for index, (line, (opened, closed)) in enumerate(zip(lines, rust_structural_brace_lines(lines))):
        if depth == 0:
            if match := re.match(r"^\s*pub\s+(?:struct|enum|trait|type)\s+([A-Za-z_][A-Za-z0-9_]*)", line):
                declarations.append((index, match.group(1)))
        depth += opened - closed
    return declarations


def exported_type_names_from_text(text: str) -> set[str]:
    """Public nominal declarations at module root, never nested core items."""
    return {name for _index, name in exported_type_declarations_from_text(text)}


def top_level_module_names_from_text(text: str) -> set[str]:
    from rust_item_utils import rust_structural_brace_lines
    names = set()
    lines = rust_semicolon_assembly_lines(text)
    depth = 0
    for line, (opened, closed) in zip(lines, rust_structural_brace_lines(lines)):
        if depth == 0:
            if match := re.match(r"^\s*(?:pub(?:\(crate\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{", line):
                names.add(match.group(1))
        depth += opened - closed
    return names


def declared_type_names_from_text(text: str) -> set[str]:
    names = set()
    depth = 0
    for line in text.splitlines():
        if depth == 0:
            if type_match := TYPE_RE.match(line):
                names.add(type_match.group(2))
            if trait_match := TRAIT_DECL_RE.match(line):
                names.add(trait_match.group(1))
        depth += brace_delta(line)
    return names | local_reexported_type_names_from_text(text)


def from_impl_keys_from_text(text: str) -> set[tuple[str, str]]:
    keys = set()
    lines = rust_semicolon_assembly_lines(text)
    for index, line in enumerate(lines):
        trait_match = TRAIT_IMPL_RE.match(impl_header_text(lines, index))
        if not trait_match:
            continue
        from_match = FROM_TRAIT_RE.match(trait_match.group(1).strip())
        if from_match:
            keys.add((from_match.group(1), impl_target_name(trait_match.group(2))))
    return keys


def remove_protected_aliases_from_shared_support(path: Path, aliases: set[str]) -> None:
    if not aliases or not path.exists():
        return
    lines = rust_semicolon_assembly_lines(path.read_text())
    alias_spans = rust_type_alias_line_extents(lines)
    kept, index = [], 0
    while index < len(lines):
        match = alias_match_at(lines, index, alias_spans)
        if match and match.group(1) in aliases:
            index = item_end(lines, index)
        else:
            kept.append(lines[index])
            index += 1
    path.write_text("".join(kept))


def remove_protected_names_from_shared_support(path: Path, names: set[str]) -> None:
    if not names or not path.exists():
        return
    lines = rust_semicolon_assembly_lines(path.read_text())
    alias_spans = rust_type_alias_line_extents(lines)
    remove = [False] * len(lines)
    index = 0
    while index < len(lines):
        line = lines[index]
        start = attached_start(lines, index)
        end = None
        type_match = TYPE_RE.match(line)
        trait_match = TRAIT_DECL_RE.match(line)
        header = impl_header_text(lines, index)
        inherent_match = inherent_impl_target_name(header)
        impl_match = TRAIT_IMPL_RE.match(header)
        alias_match = alias_match_at(lines, index, alias_spans)
        if type_match and type_match.group(2) in names:
            end = item_end(lines, index)
        elif trait_match and trait_match.group(1) in names:
            end = item_end(lines, index)
        elif inherent_match and inherent_match in names:
            end = item_end(lines, index)
        elif impl_match:
            trait_name = impl_match.group(1).strip()
            target_name = impl_match.group(2)
            from_match = FROM_TRAIT_RE.match(trait_name)
            if target_name in names or (from_match and from_match.group(1) in names):
                end = item_end(lines, index)
        elif alias_match and (alias_match.group(1) in names or alias_match.group(2) in names):
            end = item_end(lines, index)
        if end is not None:
            for remove_index in range(start, end):
                remove[remove_index] = True
            index = end
            continue
        index += 1
    path.write_text("".join(line for index, line in enumerate(lines) if not remove[index]))


def remove_protected_names_from_shared_types(path: Path, names: set[str]) -> None:
    if not names or not path.exists():
        return
    lines = rust_semicolon_assembly_lines(path.read_text())
    path.write_text("".join(line for line in lines if line.strip() not in names))


def append_missing_builtin_from_impls(
    shared_support_path: Path,
    shared_type_universe: set[str],
    primary_output_types: set[str],
    existing_from_impl_keys: set[tuple[str, str]],
) -> None:
    chunks = []
    for from_name, to_name, text in builtin_from_impls(shared_type_universe):
        if (
            from_name in primary_output_types
            or to_name in primary_output_types
            or (from_name, to_name) in existing_from_impl_keys
        ):
            continue
        chunks.append("\n" + text.rstrip() + "\n")
    if chunks:
        with shared_support_path.open("a") as shared:
            shared.write("".join(chunks))


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--cleanup-module")
    parser.add_argument("--generated-dir")
    parser.add_argument("--merge-input-dir")
    parser.add_argument("--shared-support")
    parser.add_argument("--shared-types")
    parser.add_argument("--conflicts")
    args = parser.parse_args()

    if args.cleanup_module:
        path = Path(args.cleanup_module)
        remove_duplicate_source_owned_nested_stubs(path)
        remove_duplicate_top_level_aliases(path)
        remove_duplicate_inherent_methods(path)
        return 0
    for required in ["generated_dir", "shared_support", "shared_types", "conflicts"]:
        if getattr(args, required) is None:
            parser.error(f"--{required.replace('_', '-')} is required")

    generated_dir = Path(args.generated_dir)
    rust_paths = sorted(generated_dir.glob("*.rs"))
    merge_input_dir = Path(args.merge_input_dir) if args.merge_input_dir else generated_dir
    merge_input_paths = sorted(merge_input_dir.glob("*.rs"))
    shared_support_path = Path(args.shared_support)
    existing_shared_text = (
        shared_support_path.read_text() if shared_support_path.exists() else ""
    )
    existing_shared_declared_type_names = declared_type_names_from_text(
        existing_shared_text
    )
    existing_shared_reexport_declarations = local_reexported_type_declarations_from_text(existing_shared_text)
    existing_shared_types = (
        read_existing_shared_types(Path(args.shared_types))
        | existing_shared_declared_type_names
    )
    existing_shared_from_impl_keys = from_impl_keys_from_text(existing_shared_text)
    existing_shared_alias_names = {
        match.group(1) for match in alias_matches_from_text(existing_shared_text)
    }
    existing_shared_alias_declarations = {
        match.group(1): match.group(0).strip() for match in alias_matches_from_text(existing_shared_text)
    }
    existing_shared_functions = {
        item["name"]: item for item in parse_top_level_functions_from_text(existing_shared_text)
    }
    existing_shared_function_names = set(existing_shared_functions)
    existing_shared_value_names = {
        item["name"] for item in parse_top_level_values_from_text(existing_shared_text)
    }
    def promotable_shared_name(name: str) -> bool:
        # Dependency closure may mention qualified external targets such as
        # std::path::PathBuf.  Only promote identities for which this corpus
        # actually contains a declaration; external path segments must never
        # become synthetic crate imports.
        return name not in existing_shared_types and name in candidates_by_type

    removal_only_names = set(existing_shared_alias_names)
    primary_output_types = {source_type_for(path) for path in rust_paths}
    source_shadowing_aliases = set(existing_shared_alias_names) & primary_output_types
    source_shadowing_declared_types = (
        existing_shared_declared_type_names & primary_output_types
    )
    candidates_by_type = defaultdict(list)
    alias_candidates_by_name = defaultdict(list)
    top_level_functions_by_name = defaultdict(list)
    top_level_values_by_name = defaultdict(list)
    macro_definitions_by_name = defaultdict(list)
    macro_invocations_by_name = defaultdict(list)
    for path in merge_input_paths:
        for name in prelude_support_types(path) | private_support_types(path):
            candidates_by_type[name].append(path)
        for alias, target in prelude_aliases(path):
            alias_candidates_by_name[alias].append((path, target))
        source_shadowing_aliases.update(
            alias
            for alias, _ in prelude_aliases(path)
            if alias in primary_output_types
        )
        for item in parse_top_level_functions(path):
            item_with_path = dict(item)
            item_with_path["path"] = path
            top_level_functions_by_name[item["name"]].append(item_with_path)
        for item in parse_top_level_values(path):
            item_with_path = dict(item)
            item_with_path["path"] = path
            top_level_values_by_name[item["name"]].append(item_with_path)
        for item in top_level_macro_items(path.read_text()):
            item_with_path = dict(item)
            item_with_path["path"] = path
            destination = (
                macro_definitions_by_name
                if item["kind"] == "macro_definition"
                else macro_invocations_by_name
            )
            destination[item["name"]].append(item_with_path)

    initially_selected_functions, initially_selected_values = top_level_item_dependency_closure(
        [existing_shared_text]
        + [text_without_top_level_functions(path) for path in rust_paths],
        top_level_functions_by_name,
        top_level_values_by_name,
    )

    selected = {
        name
        for name, paths in candidates_by_type.items()
        if len(paths) > 1
        and name not in primary_output_types
        and promotable_shared_name(name)
        and name not in {"Box", "String", "Vec", "Option", "Result"}
    }
    # A support identity can already be declared by the package assembler while
    # its coherent trait implementations still live in every per-file prelude.
    # Select those identities for impl extraction without re-emitting their
    # declarations or inherent methods.
    selected.update(
        name
        for name in existing_shared_declared_type_names
        if len(candidates_by_type.get(name, ())) > 1
        and name not in primary_output_types
    )
    # The assembler can seed a shared-type manifest before it has copied the
    # corresponding declaration into shared support. Those names are stripped
    # from per-file modules before this merger runs, so treating only repeated
    # or already-declared names as promotable silently discards their impls.
    # A manifest entry is an explicit cross-module ownership decision: restore
    # its complete declaration/impl surface from any raw merge input, even in a
    # one-file focused package.
    selected.update(
        name
        for name in existing_shared_types
        if candidates_by_type.get(name) and name not in primary_output_types
    )
    # The owner declaration can live inside an authoritative private module.
    # Its public root reexport still owns provider trait/inherent impls that
    # the raw generated prelude contributes at the root.
    selected.update(set(existing_shared_reexport_declarations) - primary_output_types)
    keep_last_prelude_names = set()
    protected_source_owned_nested_names = set()
    structural_source_owned_nested_names = set()
    def alias_shadows_defined_shared_owner(path: Path, alias: str) -> bool:
        # A manifest entry can reserve an alias before its definition has been
        # copied. It is not evidence of a distinct existing nominal owner.
        # Actual seed declarations, or a different actual seed alias, are.
        if alias in existing_shared_declared_type_names:
            return True
        declaration = existing_shared_alias_declarations.get(alias)
        return declaration is not None and dict(prelude_alias_declarations(path)).get(alias) != declaration
    for path in merge_input_paths:
        removal_only_names.update(prelude_types_redeclared_after_primary(path))
        # Duplicate declarations within one prelude are a local restoration
        # artifact only when that identity occurs in no sibling module. If the
        # same support type is present across modules, crate-wide coherence
        # wins: merge one declaration/impl surface and remove every local copy.
        keep_last_prelude_names.update(
            name
            for name in duplicate_prelude_types_before_primary(path)
            if len(candidates_by_type.get(name, ())) <= 1
        )
        path_support_types = prelude_support_types(path)
        path_structural_nested_names = {
            name
            for name in prelude_source_owned_nested_types(path)
            if name not in primary_output_types
        }
        structural_source_owned_nested_names.update(path_structural_nested_names)
        protected_source_owned_nested_names.update(path_structural_nested_names)
        # A module-local compatibility alias must not let an already shared
        # identity absorb the alias target's richer source-owned declaration.
        # For example, `type OutputStream = Base64OutputStream` is a fallback
        # view of the local payload when `OutputStream` is already crate-wide;
        # it is not evidence that `Base64OutputStream` itself is shared facade
        # state. Keep the target in its source module and discard only the
        # colliding alias.
        protected_source_owned_nested_names.update(
            target
            for alias, target in prelude_aliases(path)
            if alias in existing_shared_types
            and alias_shadows_defined_shared_owner(path, alias)
            and target in path_support_types
            and target not in existing_shared_types
            and target not in primary_output_types
        )
    removal_only_names.update(keep_last_prelude_names)
    removal_only_names.update(protected_source_owned_nested_names)
    source_owned_nested_alias_names = {
        alias
        for alias, variants in alias_candidates_by_name.items()
        if any(
            target in structural_source_owned_nested_names
            for _path, target in variants
        )
    }
    # A nested Java leaf alias is useful inside its declaring output module,
    # but it must not replace an already shared crate identity with the same
    # name.  `PackedCoordinateSequence.Double`, for example, may be spelled
    # `Double` lexically in that source file while unrelated modules still
    # require the shared `java.lang.Double` facade.
    source_owned_nested_alias_shared_collisions = (
        source_owned_nested_alias_names
        & (existing_shared_declared_type_names | set(candidates_by_type))
    )
    # The structural generic alias belongs beside its nested declaration.  A
    # stale assembly seed with the same simple name must be removed from
    # shared support, but must not cause the authoritative module alias to be
    # stripped as shared facade state.
    removal_only_names.difference_update(source_owned_nested_alias_names)
    # A qualified-name compatibility alias is only a fallback while its Java
    # declaration is external.  Once that declaration is translated in this
    # package, the concrete source type is authoritative.  Keep the alias in
    # the removal set so it is stripped from every prelude, but never allow it
    # to replace or absorb the source declaration itself.
    selected.update(source_shadowing_aliases)
    removal_only_names.update(source_shadowing_aliases)
    selected.update(removal_only_names - primary_output_types)
    promoted_aliases = set()
    protected_shared_aliases = {
        alias
        for alias in existing_shared_alias_names
        if alias in existing_shared_types and alias not in primary_output_types
    }
    protected_shared_aliases.update(source_owned_nested_alias_shared_collisions)
    for path in merge_input_paths:
        for alias, target in prelude_aliases(path):
            if (
                alias in existing_shared_types
                or alias in candidates_by_type
            ) and alias not in primary_output_types:
                protected_shared_aliases.add(alias)
                continue
            if target in protected_source_owned_nested_names:
                continue
            alias_variants = alias_candidates_by_name[alias]
            if (
                len({path for path, _target in alias_variants}) > 1
                and len({candidate_target for _path, candidate_target in alias_variants}) == 1
                and alias not in primary_output_types
            ):
                # Repeated generic aliases (for example Properties =
                # HashMap<String, String>) are shared facade identities too.
                # They have no struct/enum declaration, so nominal candidate
                # discovery cannot otherwise make their extension-trait impls
                # coherent at crate root.
                promoted_aliases.add(alias)
                continue
            if (
                target in selected
                and target not in protected_source_owned_nested_names
                and alias not in primary_output_types
            ):
                promoted_aliases.add(alias)
    selected.update(promoted_aliases)
    removal_only_names.update(promoted_aliases)
    selected.update(protected_shared_aliases)
    removal_only_names.update(
        protected_shared_aliases - source_owned_nested_alias_shared_collisions
    )

    # Build each raw module's top-level catalog once. Dependency closure grows
    # `selected` monotonically; reparsing every byte for every round made this
    # phase quadratic in corpus size and dependency depth.
    catalog_names = set(candidates_by_type) | set(existing_shared_types)
    catalog_names.update(alias_candidates_by_name)
    catalog_names.update(
        target
        for variants in alias_candidates_by_name.values()
        for _path, target in variants
    )
    source_owned_nested_types_by_filename = {
        path.name: prelude_source_owned_nested_types(path)
        | {
            target
            for alias, target in prelude_aliases(path)
            if alias in existing_shared_types
            and alias_shadows_defined_shared_owner(path, alias)
            and target in prelude_support_types(path)
            and target not in existing_shared_types
            and target not in primary_output_types
        }
        for path in merge_input_paths
    }
    merge_item_catalogs = {
        path: parse_items(
            path, catalog_names, source_owned_nested_types_by_filename[path.name]
        )
        for path in merge_input_paths
    }

    # A boxed interface conversion may own a private adapter found in just
    # one source unit. Duplication is not evidence of whether it is required.
    # Seed its nominal dependencies, then reuse the ordinary support closure.
    for path, items in merge_item_catalogs.items():
        for item in items:
            if item["kind"] == "trait_impl" and is_boxed_trait_conversion(
                item.get("trait_raw", ""), item.get("target", "")
            ):
                selected.update(
                    referenced_nominal_names([item["text"]], private_support_types(path))
                    - primary_output_types
                    - protected_source_owned_nested_names
                )

    # Shared seed code and a promoted declaration form one Rust coherence
    # unit. Close nominal dependencies before extracting items: otherwise a
    # root helper can retain `T: SupportTrait` while the trait declaration is
    # left in a child module and its impls are stripped as duplicate prelude.
    # Repeating over selected item bodies also captures transitive field and
    # trait dependencies without any corpus-specific allowlist.
    def promote_selected_aliases() -> bool:
        aliases_to_share = {
            alias for alias, variants in alias_candidates_by_name.items()
            if alias not in primary_output_types and alias not in source_shadowing_aliases
            and any(target in selected and target not in protected_source_owned_nested_names
                    and target not in primary_output_types for _path, target in variants)
        }
        new_aliases = aliases_to_share - selected
        selected.update(new_aliases)
        promoted_aliases.update(aliases_to_share - protected_shared_aliases)
        removal_only_names.update(aliases_to_share)
        return bool(new_aliases)

    changed = True
    while changed:
        selected_item_texts = [existing_shared_text]
        selected_item_texts.extend(
            item["text"]
            for name in initially_selected_functions
            for item in top_level_functions_by_name[name]
        )
        # A promoted static/TLS item can be the only user of a private
        # representation type. Its declaration is just as much part of the
        # shared nominal contract as a promoted function's signature/body.
        selected_item_texts.extend(
            item["text"]
            for name in initially_selected_values
            for item in top_level_values_by_name[name]
        )
        for path in merge_input_paths:
            selected_item_texts.extend(
                item["text"]
                for item in select_catalog_items(merge_item_catalogs[path], selected)
            )
        selected_item_texts.extend(coherent_macro_texts(
            selected | existing_shared_types, macro_definitions_by_name, macro_invocations_by_name
        ))
        macro_functions, macro_values = top_level_item_dependency_closure(
            selected_item_texts, top_level_functions_by_name, top_level_values_by_name
        )
        new_helpers = bool(macro_functions - initially_selected_functions or macro_values - initially_selected_values)
        initially_selected_functions.update(macro_functions)
        initially_selected_values.update(macro_values)
        selected_item_texts.extend(item["text"] for name in macro_functions for item in top_level_functions_by_name[name])
        selected_item_texts.extend(item["text"] for name in macro_values for item in top_level_values_by_name[name])
        dependencies = {
            name
            for name in referenced_nominal_names(
                selected_item_texts, set(candidates_by_type)
            )
            if name not in primary_output_types and promotable_shared_name(name)
        }
        new_dependencies = dependencies - selected
        changed = bool(new_dependencies) or new_helpers
        selected.update(new_dependencies)
        # A target can be discovered after the initial alias pass. Its aliases
        # and specialized impls belong to the same dependency closure; copying
        # just their declarations silently discards callable constructors.
        changed |= promote_selected_aliases()

    from_impls = []
    for path in merge_input_paths:
        from_impls.extend(prelude_from_impls(path))
    for _, to_name in from_impls:
        if to_name in existing_shared_types and to_name not in primary_output_types:
            # The manifest can reserve a shared identity before any seed
            # declaration exists. A conversion into that identity must not
            # suppress restoration of its declaration and inherent methods.
            if to_name in existing_shared_declared_type_names or to_name in existing_shared_alias_names:
                removal_only_names.add(to_name)
            selected.add(to_name)
    trait_impls_for_dependency = []
    for path in merge_input_paths:
        trait_impls_for_dependency.extend(prelude_trait_impls(path))
    changed = True
    while changed:
        changed = False
        for from_name, to_name in from_impls:
            if from_name in primary_output_types or to_name in primary_output_types:
                continue
            if from_name in selected and to_name not in selected and promotable_shared_name(to_name):
                selected.add(to_name)
                changed = True
            if to_name in selected and from_name not in selected and promotable_shared_name(from_name):
                selected.add(from_name)
                changed = True
        for trait_name, target_name in trait_impls_for_dependency:
            if target_name not in selected or target_name in primary_output_types:
                continue
            if not re.match(r"^[A-Za-z_][A-Za-z0-9_]*$", trait_name):
                continue
            if trait_name in primary_output_types:
                continue
            if not promotable_shared_name(trait_name):
                continue
            if trait_name not in selected:
                selected.add(trait_name)
                changed = True
        changed |= promote_selected_aliases()

    # Structural source ownership is authoritative even when an earlier
    # assembly stage seeded a facade declaration but did not record the name
    # in the shared-type manifest. Remove those stale crate-wide identities
    # before the empty-selection fast path as well as before normal merging.
    remove_protected_names_from_shared_support(
        shared_support_path,
        protected_source_owned_nested_names | source_shadowing_declared_types,
    )
    remove_protected_names_from_shared_types(
        Path(args.shared_types),
        protected_source_owned_nested_names | source_shadowing_declared_types,
    )

    # Source-shadow cleanup mutates the seed. All subsequent inventories and
    # line ranges must describe those same bytes, especially tail impl ranges.
    # An old snapshot can otherwise cut unrelated declarations or run beyond EOF.
    existing_shared_text = shared_support_path.read_text() if shared_support_path.exists() else ""
    existing_shared_declared_type_names = declared_type_names_from_text(existing_shared_text)
    existing_shared_types = read_existing_shared_types(Path(args.shared_types)) | existing_shared_declared_type_names
    existing_shared_from_impl_keys = from_impl_keys_from_text(existing_shared_text)
    existing_shared_alias_names = {
        match.group(1) for match in alias_matches_from_text(existing_shared_text)
    }
    existing_shared_alias_declarations = {
        match.group(1): match.group(0).strip() for match in alias_matches_from_text(existing_shared_text)
    }
    existing_shared_functions = {
        item["name"]: item for item in parse_top_level_functions_from_text(existing_shared_text)
    }
    existing_shared_function_names = set(existing_shared_functions)
    existing_shared_value_names = {
        item["name"] for item in parse_top_level_values_from_text(existing_shared_text)
    }

    conflict_lines = ["type\tkind\tdetail\n"]
    if not selected and not initially_selected_functions:
        append_missing_builtin_from_impls(
            shared_support_path,
            existing_shared_types,
            primary_output_types,
            existing_shared_from_impl_keys,
        )
        for path in rust_paths:
            matching_input = next(
                (candidate for candidate in merge_input_paths if candidate.name == path.name),
                path,
            )
            restore_source_owned_wrapper_impls(path, matching_input)
            remove_cross_module_source_owned_stubs(
                path,
                protected_source_owned_nested_names,
                prelude_source_owned_nested_types(matching_input),
            )
            remove_duplicate_source_owned_nested_stubs(path)
            remove_duplicate_top_level_aliases(path)
            remove_duplicate_inherent_methods(path)
        Path(args.conflicts).write_text("".join(conflict_lines))
        return 0

    items_by_path = {}
    declarations = defaultdict(list)
    aliases = defaultdict(list)
    trait_impls = defaultdict(list)
    inherent_methods = defaultdict(list)
    inherent_consts = defaultdict(list)
    for path in merge_input_paths:
        items = [
            item
            for item in select_catalog_items(merge_item_catalogs[path], selected)
            if not (
                item["name"] in source_shadowing_aliases
                and item["kind"] != "alias"
            )
        ]
        for item in items:
            if item.get("source_owned_nested") or item.get("source_owned_wrapper"):
                continue
            if item["kind"] == "decl":
                declarations[item["name"]].append((path, item["text"]))
            elif item["kind"] == "alias":
                aliases[item["name"]].append((path, item["target"], item["text"]))
            elif item["kind"] == "trait_impl":
                trait_impls[
                    (item.get("target", item["name"]), item.get("trait_raw", item["trait"]))
                ].append((path, item["text"]))
            elif item["kind"] == "inherent_impl":
                impl_header = item["text"].split("{", 1)[0].rstrip()
                for method_name, method_text in extract_methods(item["text"]):
                    inherent_methods[(item["name"], impl_header, method_name)].append(
                        (path, method_text)
                    )
                for const_name, const_text in extract_consts(item["text"]):
                    inherent_consts[(item["name"], impl_header, const_name)].append((path, const_text))
    for path in rust_paths:
        items_by_path[path] = [
            item
            for item in parse_items(
                path,
                selected,
                source_owned_nested_types_by_filename.get(path.name),
            )
            if not (
                item["name"] in source_shadowing_aliases
                and item["kind"] != "alias"
            )
        ]
        for item in items_by_path[path]:
            if item["kind"] == "alias" and (
                item["name"] in protected_shared_aliases
                or item["name"] in source_shadowing_aliases
            ) and item["name"] not in source_owned_nested_alias_names:
                item["source_owned_nested"] = False

    existing_shared_items = parse_shared_items_from_text(existing_shared_text, selected)
    generated_trait_decls = {
        name
        for name, variants in declarations.items()
        if any(
            path != shared_support_path and TRAIT_DECL_RE.search(text)
            for path, text in variants
        )
    }
    existing_shared_items_to_replace = []
    replaced_shared_decl_names = set()
    for item in existing_shared_items:
        if item["kind"] == "decl":
            name = item["name"]
            if name in generated_trait_decls:
                if not TRAIT_DECL_RE.search(item["text"]):
                    continue
                declarations[name].append((shared_support_path, item["text"]))
                existing_shared_items_to_replace.append(item)
                replaced_shared_decl_names.add(name)
                continue
            generated_variants = [
                text for path, text in declarations.get(name, []) if path != shared_support_path
            ]
            if not generated_variants:
                continue
            selected_variant, _ = preferred_decl_variant(
                [item["text"], *generated_variants]
            )
            if selected_variant != item["text"]:
                declarations[name].append((shared_support_path, item["text"]))
                existing_shared_items_to_replace.append(item)
                replaced_shared_decl_names.add(name)
        elif item["kind"] == "trait_impl" and item["trait"] in generated_trait_decls:
            trait_impls[
                (item.get("target", item["name"]), item.get("trait_raw", item["trait"]))
            ].append((shared_support_path, item["text"]))
            existing_shared_items_to_replace.append(item)

    # A package seed owns the nominal identity, but the raw generated prelude
    # can still carry a wider inherent surface. Reconcile that surface instead
    # of treating an existing declaration as a reason to discard every raw
    # method. When a seed already has an impl, include its methods in variant
    # selection and replace that impl atomically; this preserves seed-only
    # methods while allowing raw-only methods to reach the assembled crate.
    generated_inherent_names = {
        type_name for type_name, _impl_header, _method_name in inherent_methods
    } | {type_name for type_name, _impl_header, _const_name in inherent_consts}
    for item in existing_shared_items:
        if item["kind"] != "inherent_impl" or item["name"] not in generated_inherent_names:
            continue
        if item["name"] in replaced_shared_decl_names:
            # The selected declaration replaces this seed's physical layout.
            # Do not reinsert obsolete methods into the candidate inventory:
            # different generic impl headers evade per-method deduplication
            # and can resurrect constructors/field accesses for the old state.
            # The replacement declaration and its impls are one ABI contract.
            continue
        impl_header = item["text"].split("{", 1)[0].rstrip()
        for method_name, method_text in extract_methods(item["text"]):
            inherent_methods[(item["name"], impl_header, method_name)].append(
                (shared_support_path, method_text)
            )
        for const_name, const_text in extract_consts(item["text"]):
            inherent_consts[(item["name"], impl_header, const_name)].append(
                (shared_support_path, const_text)
            )
        existing_shared_items_to_replace.append(item)

    # A declaration and its inherent implementation form one representation
    # contract.  If a generated declaration carries more state than the
    # assembly seed (for example, JavaException gains `suppressed`), retaining
    # seed methods creates duplicate APIs and can preserve struct literals for
    # the obsolete representation.  The more informative declaration's own
    # implementations are authoritative, so remove the complete fallback impl.
    for item in existing_shared_items:
        if item["kind"] != "inherent_impl" or item["name"] not in replaced_shared_decl_names:
            continue
        existing_shared_items_to_replace.append(item)

    shared_chunks = []
    replaced_shared_item_ids = {id(item) for item in existing_shared_items_to_replace}
    emitted_trait_impl_keys = {
        (item.get("target", item["name"]), item.get("trait_raw", item["trait"]))
        for item in existing_shared_items
        if item["kind"] == "trait_impl" and id(item) not in replaced_shared_item_ids
    }
    emitted_trait_impl_texts = {
        item["text"].strip()
        for item in existing_shared_items
        if item["kind"] == "trait_impl" and id(item) not in replaced_shared_item_ids
    }
    shared_aliases = set()
    alias_targets = {}
    alias_declarations = {}
    emitted_from_impl_keys = set(existing_shared_from_impl_keys)
    boxed_conversion_dependencies = {
        key: referenced_nominal_names([text for _path, text in variants], selected)
        for key, variants in trait_impls.items()
        if is_boxed_trait_conversion(key[1], key[0])
    }
    for alias_name, variants in aliases.items():
        if alias_name in protected_shared_aliases:
            continue
        for _, target, declaration in variants:
            if target in selected:
                alias_targets[alias_name] = target
                alias_declarations[alias_name] = declaration
                break
    remove_shared_items(shared_support_path, existing_shared_items_to_replace)
    remove_protected_aliases_from_shared_support(
        shared_support_path,
        (protected_shared_aliases & existing_shared_declared_type_names)
        | source_shadowing_aliases
        | (
            source_owned_nested_alias_names
            - source_owned_nested_alias_shared_collisions
        ),
    )
    remove_protected_names_from_shared_support(
        shared_support_path,
        protected_source_owned_nested_names | source_shadowing_declared_types,
    )
    remove_protected_names_from_shared_types(
        Path(args.shared_types),
        protected_source_owned_nested_names | source_shadowing_declared_types,
    )
    remove_protected_names_from_shared_types(
        Path(args.shared_types), source_shadowing_aliases
    )
    remove_protected_names_from_shared_types(
        Path(args.shared_types),
        source_owned_nested_alias_names - source_owned_nested_alias_shared_collisions,
    )
    receiver_preferences = method_call_receiver_preferences(
        merge_input_paths, selected, alias_targets, merge_item_catalogs
    )
    arity_preferences = method_call_arity_preferences(
        merge_input_paths, selected, alias_targets, merge_item_catalogs
    )
    for name in sorted(selected):
        # A conversion target is normally removal-only because an authoritative
        # declaration was seeded into shared support before facade merging.
        # If a generated declaration is more informative, however, the seed
        # has just been removed above and the selected replacement must be
        # emitted.  Otherwise every module imports a type that no longer has a
        # declaration in the assembled crate.
        if (
            name in removal_only_names
            and name not in replaced_shared_decl_names
            and name not in existing_shared_declared_type_names
            and name not in existing_shared_alias_names
            and name not in protected_shared_aliases
        ):
            continue
        decls = declarations.get(name, [])
        if not decls and name in existing_shared_reexport_declarations:
            decls = [(shared_support_path, existing_shared_reexport_declarations[name])]
        protected_alias_paths = None
        if not decls and name in protected_shared_aliases and name not in existing_shared_declared_type_names:
            # An existing alias owns a real specialized inherent surface too.
            # Its impls can have been removed for reconciliation above; no
            # struct/enum declaration exists to drive their re-emission.
            # Only raw aliases with the same fixed arguments may contribute:
            # sharing a nominal generic base does not make Local and Sync
            # implementations interchangeable.
            declaration = existing_shared_alias_declarations.get(name)
            if declaration is None:
                candidates = {text.strip() for _path, _target, text in aliases.get(name, [])}
                if len(candidates) == 1:
                    declaration = candidates.pop()
            if declaration is not None:
                protected_alias_paths = {shared_support_path}
                decls = [(shared_support_path, declaration)]
                for path, _target, candidate in aliases.get(name, []):
                    if candidate.strip() == declaration:
                        protected_alias_paths.add(path)
                        decls.append((path, declaration))
                if name not in existing_shared_alias_names:
                    shared_aliases.add(name)
        unique_decls = []
        seen_decls = set()
        for _, text in decls:
            if text not in seen_decls:
                unique_decls.append(text)
                seen_decls.add(text)
        if not unique_decls:
            continue
        selected_decl, selected_decl_reason = preferred_decl_variant(unique_decls)
        selected_decl_paths = {
            path for path, text in decls if text == selected_decl
        }
        selected_decl_is_trait = bool(TRAIT_DECL_RE.search(selected_decl))
        declaration_is_already_shared = (
            (name in existing_shared_declared_type_names
             or (protected_alias_paths is not None and name in existing_shared_alias_names))
            and name not in generated_trait_decls
            and name not in replaced_shared_decl_names
        )
        if len(unique_decls) > 1:
            conflict_lines.append(
                f"{name}\tdeclaration\tkept {selected_decl_reason} of {len(unique_decls)} variants\n"
            )
        selected_decl = (
            crate_visible_top_level_type(merge_trait_declarations(
                name,
                [
                    declaration
                    for declaration in unique_decls
                    if TRAIT_DECL_RE.search(declaration)
                ],
            ))
            if selected_decl_is_trait
            else crate_visible_top_level_type(selected_decl)
        )
        derived_traits = derived_traits_for_decl(selected_decl)
        if not declaration_is_already_shared:
            shared_chunks.append(box_self_recursive_fields(name, selected_decl).rstrip() + "\n")

        method_variants_by_header_and_name = defaultdict(list)
        consts_by_header = defaultdict(list)
        emitted_const_names = set()
        if not selected_decl_is_trait:
            for (type_name, impl_header, const_name), variants in sorted(inherent_consts.items()):
                if not item_targets_name(type_name, name, alias_targets):
                    continue
                emitted_header = resolved_inherent_impl_header(type_name, impl_header, name, alias_declarations)
                unique_variants = []
                seen_consts = set()
                for path, text in variants:
                    if protected_alias_paths is not None and path not in protected_alias_paths:
                        continue
                    if text not in seen_consts:
                        unique_variants.append(text)
                        seen_consts.add(text)
                if not unique_variants:
                    continue
                if len(unique_variants) > 1:
                    conflict_lines.append(
                        f"{name}\tconst\t{const_name}: kept first of {len(unique_variants)} variants\n"
                    )
                if (emitted_header, const_name) in emitted_const_names:
                    continue
                consts_by_header[emitted_header].append(
                    normalize_const_for_impl_target(name, unique_variants[0], alias_targets)
                )
                emitted_const_names.add((emitted_header, const_name))
            for const_name, const_text in builtin_inherent_consts(name):
                emitted_header = inherent_impl_header_for_decl(name, selected_decl, selected_decl_is_trait)
                if (emitted_header, const_name) not in emitted_const_names:
                    consts_by_header[emitted_header].append(const_text)
                    emitted_const_names.add((emitted_header, const_name))
        for (type_name, impl_header, method_name), variants in sorted(
            inherent_methods.items()
        ):
            if not item_targets_name(type_name, name, alias_targets):
                continue
            if selected_decl_is_trait and not re.search(
                rf"\bdyn\s+{re.escape(name)}(?:\s*<|\b)", impl_header
            ):
                # Inherent impls emitted beside an opaque fallback struct do
                # not belong to the source interface selected above.
                continue
            for path, text in variants:
                if protected_alias_paths is not None and path not in protected_alias_paths:
                    continue
                emitted_header = resolved_inherent_impl_header(type_name, impl_header, name, alias_declarations)
                method_variants_by_header_and_name[(
                    emitted_header,
                    method_name,
                )].append((path, text))
        methods_by_header = defaultdict(list)
        for (impl_header, method_name), variants in sorted(
            method_variants_by_header_and_name.items()
        ):
            unique_variants = []
            seen_methods = set()
            for path, text in variants:
                if text not in seen_methods:
                    unique_variants.append((path, text))
                    seen_methods.add(text)
            if len(unique_variants) > 1:
                conflict_lines.append(
                    f"{name}\tmethod\t{method_name}: kept preferred of {len(unique_variants)} variants\n"
                )
            preferred_receiver_kinds = receiver_preferences.get((name, method_name), set())
            # Struct literals in constructors and factories must describe the
            # declaration that survives the merge. Prefer methods emitted
            # beside that declaration after honoring observed call shape, so
            # a richer facade cannot inherit a narrower initializer.
            representation_family_variants = {
                text
                for path, text in unique_variants
                if path in selected_decl_paths
            }
            methods_by_header[impl_header].append(
                best_method_variant(
                    method_name,
                    [text for _, text in unique_variants],
                    preferred_receiver_kinds,
                    arity_preferences.get((name, method_name), set()),
                    representation_family_variants,
                )
            )
        for impl_header, consts_for_type in sorted(consts_by_header.items()):
            shared_chunks.append(f"\n{impl_header} {{\n")
            for const in consts_for_type:
                shared_chunks.append("    " + const.replace("\n", "\n    ").rstrip() + "\n")
            shared_chunks.append("}\n")
        for impl_header, methods_for_impl in sorted(methods_by_header.items()):
            shared_chunks.append(f"\n{impl_header} {{\n")
            for method in methods_for_impl:
                shared_chunks.append("    " + method.replace("\n", "\n    ").rstrip() + "\n")
            shared_chunks.append("}\n")

        for (type_name, trait_raw), variants in sorted(trait_impls.items()):
            trait_name = trait_impl_name(trait_raw)
            from_match = FROM_TRAIT_RE.match(trait_raw)
            belongs_to_type = item_targets_name(impl_target_name(type_name), name, alias_targets) or item_targets_name(
                retained_impl_owner(type_name) or "", name, alias_targets
            )
            belongs_to_from_source = from_match is not None and item_targets_name(
                impl_target_name(from_match.group(1)), name, alias_targets
            )
            belongs_to_boxed_dyn_trait = boxed_dyn_trait_target_name(type_name) == name
            belongs_to_adapter_dependency = name in boxed_conversion_dependencies.get(
                (type_name, trait_raw), ()
            )
            if selected_decl_is_trait and belongs_to_type and not is_dyn_trait_target(type_name):
                # Bare targets synthesized for an opaque struct are invalid
                # once the declaration is a trait. Explicit dyn targets are
                # valid source interface capability implementations.
                continue
            if not (
                belongs_to_type
                or belongs_to_from_source
                or belongs_to_boxed_dyn_trait
                or belongs_to_adapter_dependency
            ):
                continue
            trait_impl_key = (type_name, trait_raw)
            if trait_impl_key in emitted_trait_impl_keys:
                continue
            unique_variants = []
            seen_traits = set()
            for _, text in variants:
                if text not in seen_traits:
                    unique_variants.append(text)
                    seen_traits.add(text)
            selected_trait_impl, selected_trait_reason = preferred_trait_impl_variant(
                unique_variants
            )
            if len(unique_variants) > 1:
                conflict_lines.append(
                    f"{name}\ttrait_impl\t{trait_name}: kept {selected_trait_reason} of {len(unique_variants)} variants\n"
                )
            if trait_is_derived_by_decl(trait_name, derived_traits):
                continue
            if from_match:
                emitted_from_impl_keys.add(
                    (from_match.group(1), impl_target_name(type_name))
                )
            emitted_trait_impl_keys.add(trait_impl_key)
            if selected_trait_impl.strip() not in emitted_trait_impl_texts:
                shared_chunks.append("\n" + selected_trait_impl.rstrip() + "\n")
                emitted_trait_impl_texts.add(selected_trait_impl.strip())
        if selected_decl_is_trait:
            selected_trait_method_abis = {
                method_name: method_abi_signature(method_text)
                for method_name, method_text in extract_trait_methods(selected_decl)
            }
            for (type_name, trait_raw), variants in sorted(trait_impls.items()):
                trait_name = trait_impl_name(trait_raw)
                if trait_name != name:
                    continue
                trait_impl_key = (type_name, trait_raw)
                if trait_impl_key in emitted_trait_impl_keys:
                    continue
                if not (
                    trait_impl_target_can_be_emitted_without_decl(
                        type_name, variants[0][1]
                    )
                    or type_name in promoted_aliases
                    or type_name in existing_shared_types
                ):
                    continue
                if any(has_associated_definitions(text) for _, text in variants):
                    # Associated definitions and their methods are one ABI.
                    # Method-only reconciliation silently discarded `type`
                    # and private trait constants, and mixing variants here
                    # could select methods for a different associated type.
                    selected_impl, reason = preferred_trait_impl_variant(
                        list(dict.fromkeys(text for _, text in variants))
                    )
                    shared_chunks.append("\n" + selected_impl.rstrip() + "\n")
                    emitted_trait_impl_keys.add(trait_impl_key)
                    conflict_lines.append(
                        f"{type_name}\ttrait_impl\t{name}: kept atomic associated contract ({reason})\n"
                    )
                    continue
                methods_by_name = defaultdict(list)
                for _, text in variants:
                    for method_name, method_text in extract_methods(text):
                        methods_by_name[method_name].append(method_text)
                if not methods_by_name:
                    continue
                impl_header = variants[0][1].split("{", 1)[0].rstrip()
                shared_chunks.append(f"\n{impl_header} {{\n")
                for method_name, method_variants in sorted(methods_by_name.items()):
                    unique_variants = []
                    seen_methods = set()
                    for text in method_variants:
                        if text not in seen_methods:
                            unique_variants.append(text)
                            seen_methods.add(text)
                    if len(unique_variants) > 1:
                        conflict_lines.append(
                            f"{type_name}\ttrait_impl\t{name}.{method_name}: kept preferred of {len(unique_variants)} variants\n"
                        )
                    # A merged trait declaration is the crate-wide ABI. A
                    # concrete-looking facade variant may be more informative
                    # in isolation but is not a valid implementation when the
                    # selected trait method returns an erased carrier. Prefer
                    # exact ABI matches before applying ordinary quality ranks.
                    required_abi = selected_trait_method_abis.get(method_name)
                    abi_variants = [
                        text
                        for text in unique_variants
                        if required_abi is not None
                        and method_abi_signature(text) == required_abi
                    ]
                    selected_method = best_method_variant(
                        method_name, abi_variants or unique_variants, set()
                    )
                    shared_chunks.append(
                        "    " + selected_method.replace("\n", "\n    ").rstrip() + "\n"
                    )
                shared_chunks.append("}\n")
                emitted_trait_impl_keys.add(trait_impl_key)
        shared_chunks.append("\n")

    shared_type_universe = selected | existing_shared_types
    existing_from_impl_keys = emitted_from_impl_keys
    for from_name, to_name, text in builtin_from_impls(shared_type_universe):
        if (
            from_name in primary_output_types
            or to_name in primary_output_types
            or (from_name, to_name) in existing_from_impl_keys
        ):
            continue
        shared_chunks.append("\n" + text.rstrip() + "\n")

    # Seed dependency discovery from the stripped output modules as well as
    # shared declarations.  Calls from translated source bodies otherwise lose
    # helpers that were present in every per-file prelude but were not reached
    # by another shared helper.
    selected_functions, selected_values = top_level_item_dependency_closure(
        [existing_shared_text]
        + shared_chunks
        + coherent_macro_texts(selected | existing_shared_types, macro_definitions_by_name, macro_invocations_by_name)
        + [text_without_top_level_functions(path) for path in rust_paths],
        top_level_functions_by_name,
        top_level_values_by_name,
    )
    promote_existing_top_level_functions(shared_support_path, selected_functions)
    merged_existing_functions = {}
    for function_name in sorted(selected_functions):
        variants = []
        seen_functions = set()
        if function_name in existing_shared_functions:
            variants.append(existing_shared_functions[function_name]["text"])
            seen_functions.add(variants[0])
        for item in top_level_functions_by_name[function_name]:
            text = item["text"]
            if text in seen_functions:
                continue
            variants.append(text)
            seen_functions.add(text)
        if not variants:
            continue
        if function_name == "java_native_public_noarg_method_lookup" and any(
            "// java2rust: public-method-catalogue-begin" in text for text in variants
        ):
            merged = merge_public_method_catalogues(variants)
        else:
            merged = merge_additive_runtime_registries(variants) if len(variants) > 1 else None
        if merged is not None:
            conflict_lines.append(f"{function_name}\tfunction\tmerged runtime registrations from {len(variants)} variants\n")
            if function_name in existing_shared_function_names:
                merged_existing_functions[function_name] = crate_visible_top_level_function(merged)
            else:
                shared_chunks.append("\n" + crate_visible_top_level_function(merged).rstrip() + "\n")
            continue
        if function_name in existing_shared_function_names:
            continue
        if len(variants) > 1:
            conflict_lines.append(
                f"{function_name}\tfunction\tkept first of {len(variants)} variants\n"
            )
        shared_chunks.append(
            "\n" + crate_visible_top_level_function(variants[0]).rstrip() + "\n"
        )

    if merged_existing_functions:
        text = shared_support_path.read_text()
        lines = rust_semicolon_assembly_lines(text)
        items = parse_top_level_functions_from_text(text)
        for item in reversed(items):
            if item["name"] in merged_existing_functions:
                lines[item["start"]:item["end"]] = [merged_existing_functions[item["name"]]]
        shared_support_path.write_text("".join(lines))

    emitted_value_texts = {item["text"].strip() for item in parse_top_level_values_from_text(existing_shared_text)}
    for value_name in sorted(selected_values):
        if value_name in existing_shared_value_names:
            continue
        variants = []
        seen_values = set()
        for item in top_level_values_by_name[value_name]:
            text = item["text"]
            if text in seen_values:
                continue
            variants.append(text)
            seen_values.add(text)
        if not variants:
            continue
        if len(variants) > 1:
            conflict_lines.append(
                f"{value_name}\tvalue\tkept first of {len(variants)} variants\n"
            )
        emitted = crate_visible_top_level_value(variants[0]).strip()
        if emitted not in emitted_value_texts:
            shared_chunks.append("\n" + emitted + "\n")
            emitted_value_texts.add(emitted)


    # Macro-generated impls are coherence-bearing support just like explicit
    # impl blocks. If a repeated prelude macro defines implementations for a
    # promoted trait, move one definition and its unique invocations alongside
    # that trait. Dropping these items leaves the trait visible but silently
    # removes implementations (for example String support for Arrays helpers).
    shared_dependency_names = (
        selected
        | existing_shared_types
        | selected_functions
        | selected_values
    )
    selected_macro_names = set()
    for name, definitions in macro_definitions_by_name.items():
        if not macro_invocations_by_name.get(name):
            continue
        # A coherence family follows its shared trait/type even when only
        # one input provided it. Coarse prelude stripping may already have
        # removed that sole definition and invocation from the source module.
        if any(
            referenced_nominal_names([item["text"]], shared_dependency_names)
            for item in definitions
        ):
            selected_macro_names.add(name)

    existing_shared_macro_items = top_level_macro_items(existing_shared_text)
    existing_shared_macros = {
        item["name"]
        for item in existing_shared_macro_items
        if item["kind"] == "macro_definition"
    }
    existing_macro_invocation_identifiers = set()
    for item in existing_shared_macro_items:
        if item["kind"] == "macro_invocation":
            existing_macro_invocation_identifiers.update(
                identifier_names(item["text"])
            )
    for name in sorted(selected_macro_names):
        definitions = []
        seen_definitions = set()
        for item in macro_definitions_by_name[name]:
            if item["text"] in seen_definitions:
                continue
            definitions.append(item["text"])
            seen_definitions.add(item["text"])
        if len(definitions) > 1:
            conflict_lines.append(
                f"{name}\tmacro_definition\tkept first of {len(definitions)} variants\n"
            )
        # The package assembler may already provide the same coherence family
        # through a differently named shared macro. Its invocation names the
        # generated trait even when the macro body accepts that trait as a
        # metavariable. Do not invoke a second prelude macro whose body names
        # that already-covered trait; Rust would see duplicate impls after
        # expansion. Other macro families (whose generated traits are absent)
        # still move normally.
        generated_shared_names = (
            referenced_nominal_names(definitions, shared_dependency_names)
            if definitions
            else set()
        )
        if generated_shared_names & existing_macro_invocation_identifiers:
            continue
        if definitions and name not in existing_shared_macros:
            shared_chunks.append("\n" + definitions[0].rstrip() + "\n")

        invocations = []
        seen_invocations = set()
        for item in macro_invocations_by_name[name]:
            if item["text"] in seen_invocations:
                continue
            invocations.append(item["text"])
            seen_invocations.add(item["text"])
        for invocation in invocations:
            if invocation.strip() not in existing_shared_text:
                shared_chunks.append("\n" + invocation.rstrip() + "\n")

    for alias_name, variants in sorted(aliases.items()):
        if alias_name in protected_shared_aliases or alias_name in source_shadowing_aliases:
            continue
        if alias_name not in promoted_aliases and not any(
            target in selected for _, target, _ in variants
        ):
            continue
        unique_variants = []
        seen_aliases = set()
        for _, _, text in variants:
            if text not in seen_aliases:
                unique_variants.append(text)
                seen_aliases.add(text)
        if len(unique_variants) > 1:
            conflict_lines.append(
                f"{alias_name}\talias\tkept first of {len(unique_variants)} variants\n"
            )
        shared_chunks.append(unique_variants[0])
        shared_aliases.add(alias_name)

    with Path(args.shared_support).open("a") as shared:
        if shared_chunks:
            shared.write("\n")
            shared.write("".join(shared_chunks))

    with Path(args.shared_types).open("a") as shared_types:
        for name in sorted((selected - removal_only_names) | shared_aliases):
            shared_types.write(f"{name}\n")
        for name in sorted(selected_functions):
            shared_types.write(f"{name}\n")
        for name in sorted(selected_values):
            shared_types.write(f"{name}\n")

    shared_alias_text = {
        match.group(1): match.group(0).strip()
        for match in alias_matches_from_text(shared_support_path.read_text())
        if match.group(1) in shared_aliases
    }
    for path, items in items_by_path.items():
        matching_input = next(
            (candidate for candidate in merge_input_paths if candidate.name == path.name),
            path,
        )
        restore_source_owned_wrapper_impls(path, matching_input)
        if selected_functions:
            items = items + [
                item
                for item in parse_top_level_functions(path)
                if item["name"] in selected_functions
            ]
        if selected_values:
            items = items + [
                item
                for item in parse_top_level_values(path)
                if item["name"] in selected_values
            ]
        if selected_macro_names:
            items = items + [
                item
                for item in top_level_macro_items(path.read_text())
                if item["name"] in selected_macro_names
            ]
        remove_items(
            path,
            items,
            removal_only_names,
            keep_last_prelude_names,
            selected - removal_only_names,
        )
        remove_cross_module_source_owned_stubs(
            path,
            protected_source_owned_nested_names,
            source_owned_nested_types_by_filename.get(path.name, set()),
        )
        remove_duplicate_source_owned_nested_stubs(path)
        remove_duplicate_top_level_aliases(path)
        remove_duplicate_inherent_methods(path)

        # Reconciliation above can restore dependency-bearing items after the
        # original item catalog was captured. Re-read aliases against the final
        # shared declaration, rather than leaving an imported private alias
        # redeclared locally (or removing a different SOURCE alias by name).
        remove_repeated_shared_aliases(
            path, shared_alias_text,
            source_owned_nested_types_by_filename.get(path.name),
        )

    Path(args.conflicts).write_text("".join(conflict_lines))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
