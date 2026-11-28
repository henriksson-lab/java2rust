"""Validate independent original-source metadata, never translated body admission."""
from collections import Counter
import codecs
import hashlib
from pathlib import Path


def require(condition, message):
    if not condition:
        raise RuntimeError('Original declaration census: ' + message)


def validate_census(report, source_root, expected_inputs, production_paths, source_encoding='UTF-8'):
    source_root = Path(source_root).resolve()
    require(report.get('schema') == 1, 'unknown schema')
    require(report.get('analyze_success') is True and report.get('metadata_valid') is True,
            'analysis or declaration metadata incomplete')
    require(report.get('row_validation_issues') == [], 'declaration issues remain')
    require(Path(report.get('source_root', '')).resolve() == source_root, 'source root differs')
    require(codecs.lookup(report.get('source_encoding', '')).name
            == codecs.lookup(source_encoding).name, 'source encoding differs')
    require(set(production_paths) <= set(expected_inputs), 'unknown production input')
    inputs = report.get('inputs', [])
    require(len(inputs) == len(expected_inputs), 'input count differs')
    observed = {row['relative_path']: row['sha256'] for row in inputs}
    require(observed == expected_inputs, 'input path/hash census differs')

    texts = {}
    for relative, digest in expected_inputs.items():
        path = source_root / relative
        require(not Path(relative).is_absolute() and '..' not in Path(relative).parts,
                'input escapes source root')
        require(path.resolve().is_relative_to(source_root) and not path.is_symlink(),
                'input symlink or escaped source root')
        raw = path.read_bytes()
        require(hashlib.sha256(raw).hexdigest() == digest, 'source content changed: ' + relative)
        texts[relative] = raw.decode(source_encoding).encode('utf-16-le')

    def validate_span(span, text, description):
        require(isinstance(span, dict) and span.get('valid') is True,
                'invalid source span: ' + description)
        start, end = span.get('start_utf16'), span.get('end_utf16')
        require(type(start) is int and type(end) is int and 0 <= start <= end <= len(text) // 2,
                'source span outside original input: ' + description)
        selected = text[start * 2:end * 2].decode('utf-16-le').encode('utf-8')
        require(hashlib.sha256(selected).hexdigest() == span.get('sha256_utf8'),
                'original source span hash differs: ' + description)

    groups = {'production': Counter(), 'observer': Counter()}
    owners, ids = set(), set()
    rows = report.get('explicit_rows', [])
    for row in rows:
        relative = row.get('relative_path')
        require(relative in expected_inputs and row.get('source_sha256') == expected_inputs[relative],
                'declaration does not belong to a staged input')
        require(row.get('origin') == 'explicit_source', 'explicit row has a derived origin')
        identity = row.get('id_sha256')
        require(isinstance(identity, str) and len(identity) == 64 and identity not in ids,
                'missing or duplicate declaration identity')
        ids.add(identity)
        kind = row.get('kind')
        require(kind in {'type', 'method', 'constructor', 'field',
                         'static_initializer', 'instance_initializer'}, 'unknown declaration kind')
        require(bool(row.get('owner_binary')), 'missing declaration owner')
        if kind == 'type':
            owners.add(row['owner_binary'])
        if kind not in {'static_initializer', 'instance_initializer'}:
            descriptor = row.get('erased_descriptor')
            require(row.get('element_resolved') is True and isinstance(descriptor, str)
                    and bool(descriptor) and '!unresolved:' not in descriptor,
                    'unresolved declaration element or descriptor')
        validate_span(row.get('span'), texts[relative], identity)
        if row.get('has_source_body_or_initializer') is True:
            validate_span(row.get('body_or_initializer_span'), texts[relative], identity + ':body')
        else:
            require(row.get('body_or_initializer_span') is None, 'unlabelled executable source span')
        groups['production' if relative in production_paths else 'observer'][kind] += 1
    require(all(row['owner_binary'] in owners for row in rows), 'member owner missing from type census')
    for row in report.get('derived_analyzed_members', []):
        require(row.get('origin') == 'javac_analyzed_not_explicit_parse_member'
                and row.get('owner_binary') in owners, 'invalid derived member provenance')
    source_type_inputs = {row['relative_path'] for row in rows if row['kind'] == 'type'}
    for item in inputs:
        relative = item['relative_path']
        require((item.get('top_level_declaration_count', 0) > 0) == (relative in source_type_inputs),
                'source type/input disposition mismatch')
    return dict(scope='Independent original declaration metadata only; no Rust body admission proof',
                input_count=len(inputs), explicit_declaration_count=len(rows),
                counts={name: dict(sorted(counts.items())) for name, counts in groups.items()},
                derived_analyzed_member_count=len(report.get('derived_analyzed_members', [])),
                source_spans_independently_replayed=True)
