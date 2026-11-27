"""Finite Linux rustc/Cargo dep-info exclusion proof for normal producer reuse.
No compiler execution. The runner still owns all source/tool/dependency bookends.
"""
import hashlib
import json
import re
from pathlib import Path


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def make_rules(data):
    """Parse the finite emitted Rust make format, never evaluate make syntax."""
    text = data.decode('utf-8', errors='strict')
    require('\x00' not in text and '\r' not in text, 'unsupported dep-info encoding')
    text = text.replace('\\\n', ' ')
    rules, environment = [], {}
    for line in text.splitlines():
        if not line.strip():
            continue
        if line.startswith('# env-dep:'):
            key, sep, value = line[len('# env-dep:'):].partition('=')
            require(re.fullmatch(r'[A-Za-z_][A-Za-z_0-9]*', key) is not None,
                    'malformed environment dependency')
            require(key not in environment, 'duplicate environment dependency')
            environment[key] = value if sep else None
            continue
        words, token, separator = [], [], None
        i = 0
        def flush():
            if token:
                words.append(''.join(token))
                token.clear()
        while i < len(line):
            c = line[i]
            if c == '\\':
                i += 1
                require(i < len(line) and line[i] in ' \\#:\t',
                        'unsupported or truncated make escape')
                token.append(line[i])
            elif c == '$':
                require(i + 1 < len(line) and line[i + 1] == '$',
                        'make variable expansion is unsupported')
                token.append('$')
                i += 1
            elif c in ' \t':
                flush()
            elif c == ':':
                require(separator is None, 'multiple unescaped rule separators')
                flush()
                separator = len(words)
            else:
                require(c not in '#;|', 'unsupported make syntax')
                token.append(c)
            i += 1
        flush()
        require(separator is not None and separator > 0, 'missing rule target/separator')
        rules.append((words[:separator], words[separator:]))
    require(bool(rules), 'empty dep-info')
    return rules, environment


def absolute(path, cwd):
    p = Path(path)
    return (p if p.is_absolute() else cwd / p).resolve()


def fixture_roots(source_root, fixture_relative, live_fixture=None):
    relative = Path(fixture_relative)
    require(not relative.is_absolute() and relative.parts
            and all(p not in ('.', '..') for p in relative.parts), 'invalid fixture-relative path')
    roots = [str((Path(source_root).resolve() / relative).resolve())]
    if live_fixture is not None:
        roots.append(str(Path(live_fixture).resolve()))
    return sorted(set(roots))


def artifact_output(name, record):
    require(record.get('reason') == 'compiler-artifact'
            and record.get('profile', {}).get('test') is False,
            'not a normal Cargo artifact')
    if name == 'cli':
        require(record['target']['kind'] == ['bin'] and record.get('executable'), 'wrong CLI role')
        output = Path(record['executable'])
        require(str(output) in record['filenames'], 'CLI output absent from record')
        info = output.with_name(output.name + '.d')
    elif name == 'regular-rlib':
        require(record['target']['kind'] == ['lib'], 'wrong regular library role')
        libs = [Path(p) for p in record['filenames'] if p.endswith('.rlib')]
        require(len(libs) == 1, 'missing/ambiguous regular rlib')
        output = libs[0]
        require(output.name.startswith('lib'), 'unexpected rlib filename')
        info = (output.with_name(output.name[3:-5] + '.d')
                if output.parent.name == 'deps' else output.with_suffix('.d'))
    else:
        raise ValueError('unexpected producer role')
    require(output.is_absolute() and info.is_absolute(), 'Cargo outputs must be absolute')
    return output, info


def check_epoch(roles, cargo_log, source_root):
    source_root = Path(source_root).resolve()
    records = []
    for line in Path(cargo_log).read_text().splitlines():
        try:
            records.append(json.loads(line))
        except json.JSONDecodeError:
            continue
    finished = [r for r in records if r.get('reason') == 'build-finished']
    require(len(finished) == 1 and finished[0].get('success') is True, 'incomplete Cargo epoch')
    require(set(roles) == {'cli', 'regular-rlib'}, 'need exactly normal CLI and regular rlib')
    for name, role in roles.items():
        record = role['cargo_artifact']
        require(sum(r == record for r in records) == 1, 'role record missing/ambiguous in Cargo epoch')
        require(Path(record['manifest_path']).resolve() == source_root / 'Cargo.toml', 'foreign root manifest')
        require(sha(role['path']) == role['sha256'], 'copied artifact hash differs')
        if 'cargo_json_sha256' in role:
            require(role['cargo_json_sha256'] == sha(cargo_log), 'role Cargo-log hash differs')
        artifact_output(name, record)


def dependencies(data, record, output, info, cwd, waived_roots):
    rules, environment = make_rules(data)
    normalized = [([absolute(t, cwd) for t in ts],
                   [absolute(d, cwd) for d in ds]) for ts, ds in rules]
    wanted = [ds for ts, ds in normalized if output in ts]
    require(len(wanted) == 1 and bool(wanted[0]), 'missing/ambiguous output dependency rule')
    deps = set(wanted[0])
    # Refuse extra nonempty rule dependencies rather than silently discarding them.
    require(all(not ds or set(ds) == deps for _, ds in normalized), 'inconsistent dependency rules')
    require(all(all(t in deps for t in ts) for ts, ds in normalized if not ds), 'foreign phony target')
    require(Path(record['target']['src_path']).resolve() in deps, 'crate source missing from dep-info')
    roots = [Path(p).resolve() for p in waived_roots]
    require(all(not any(d == r or d.is_relative_to(r) for r in roots) for d in deps),
            'waived fixture is a normal compiled input')
    require(all(d.is_file() for d in deps), 'missing retained compiler source dependency')
    return {'dependencies': {str(d): sha(d) for d in sorted(deps)},
            'environment_dependencies': environment,
            'original_output': str(output), 'original_dep_info': str(info)}


def capture_proof(roles, cargo_log, source_root, waived_roots, retained_dir, cwd=None):
    source_root = Path(source_root).resolve()
    cwd = Path(cwd or source_root).resolve()
    check_epoch(roles, cargo_log, source_root)
    retained_dir = Path(retained_dir)
    require(not retained_dir.exists(), 'retained dep-info directory must be fresh')
    entries = {}
    # Validate both before mutating the retained directory.
    for name, role in roles.items():
        output, info = artifact_output(name, role['cargo_artifact'])
        require(info.is_file(), 'exact Cargo output dep-info is missing')
        require(output.is_file() and sha(output) == role['sha256'], 'original output differs from copied role')
        data = info.read_bytes()
        entry = dependencies(data, role['cargo_artifact'], output, info, cwd, waived_roots)
        entry.update(role_path=role['path'], artifact_sha256=role['sha256'],
                     cargo_artifact=role['cargo_artifact'], dep_info_sha256=hashlib.sha256(data).hexdigest())
        entries[name] = (entry, data)
    retained_dir.mkdir()
    for name, (entry, data) in entries.items():
        dest = (retained_dir / (name + '.d')).resolve()
        with dest.open('xb') as stream:
            stream.write(data)
        require(sha(dest) == entry['dep_info_sha256'], 'retained dep-info differs')
        entry['retained_dep_info'] = str(dest)
    return {'schema': 1, 'source_root': str(source_root), 'cwd': str(cwd),
            'cargo_log_sha256': sha(cargo_log),
            'waived_roots': sorted(set(str(Path(p).resolve()) for p in waived_roots)),
            'roles': {name: pair[0] for name, pair in entries.items()}}


def recreate_proof(proof, roles, cargo_log, source_root, waived_roots):
    """Revalidate from retained .d; original Cargo target may already be retired."""
    require(proof.get('schema') == 1, 'unsupported dep-info proof schema')
    source_root = Path(source_root).resolve()
    require(proof['source_root'] == str(source_root), 'source epoch differs')
    require(proof['cargo_log_sha256'] == sha(cargo_log), 'Cargo epoch log changed')
    roots = sorted(set(str(Path(p).resolve()) for p in waived_roots))
    require(proof['waived_roots'] == roots, 'fixture waiver roots changed')
    check_epoch(roles, cargo_log, source_root)
    require(set(proof['roles']) == set(roles), 'dep-info role census differs')
    for name, role in roles.items():
        entry = proof['roles'][name]
        require(entry['cargo_artifact'] == role['cargo_artifact']
                and entry['role_path'] == role['path']
                and entry['artifact_sha256'] == role['sha256'], 'dep-info role association changed')
        retained = Path(entry['retained_dep_info'])
        require(sha(retained) == entry['dep_info_sha256'], 'retained dep-info changed')
        output, info = artifact_output(name, role['cargo_artifact'])
        actual = dependencies(retained.read_bytes(), role['cargo_artifact'], output,
                              info, Path(proof['cwd']), waived_roots)
        require(all(entry[k] == v for k, v in actual.items()), 'dependency census/content changed')
    return True


RETRY_RECIPES = frozenset({
    'scripts/verify-commons-cli-component.py',
    'scripts/verify-jvm-component-delivery.py',
    'scripts/jvm_component_dep_info.py',
    'scripts/test_jvm_component_dep_info.py',
})


def validate_additional_exclusions(proof, roots):
    """After exact proof replay, independently exclude newly reviewed recipes.

    Historical waiver roots are immutable. A newer retry policy must prove its
    extra roots absent from BOTH actual compiled closures, not rewrite that proof.
    """
    require(set(proof['roles']) == {'cli', 'regular-rlib'}, 'exclusion role census differs')
    requested = sorted(set(str(Path(p).resolve()) for p in roots))
    for entry in proof['roles'].values():
        dependencies = [Path(p).resolve() for p in entry['dependencies']]
        require(all(not any(p == Path(r) or p.is_relative_to(Path(r)) for r in requested)
                    for p in dependencies), 'new retry waiver is a normal compiled input')
    return requested


def validate_source_delta(old_rows, current_rows, fixture_relative):
    """Finite waiver, independently constrained by the compiled-input proof."""
    fixture_relative = Path(fixture_relative) if fixture_relative is not None else None
    def allowed(path):
        return path in RETRY_RECIPES or (fixture_relative is not None
                                        and Path(path).is_relative_to(fixture_relative))
    require({p: h for p, h in old_rows.items() if not allowed(p)}
            == {p: h for p, h in current_rows.items() if not allowed(p)},
            'producer reuse compiler/runtime/nonrecipe source mismatch')


def archived_tool_rows(old_tools, current_tools, root, old_source, old_rows):
    """Only exact reviewed recipes relocate to byte-authenticated frozen copies."""
    root, old_source = Path(root).resolve(), Path(old_source).resolve()
    guarded = {}
    for path, digest in old_tools.items():
        p = Path(path)
        relative = str(p.relative_to(root)) if p.is_relative_to(root) else None
        if relative in RETRY_RECIPES:
            archived = old_source / relative
            require(old_rows.get(relative) == digest and sha(archived) == digest,
                    'archived recipe hash/census mismatch')
            guarded[str(archived)] = digest
        else:
            require(current_tools.get(path) == digest,
                    'reused external/nonrecipe tool epoch differs')
            guarded[path] = digest
    return guarded


def validate_original_supplement(proof):
    """Bootstrap only: an old receipt did not retain .d, so inspect its actual
    still-present outputs now. This is new supplemental evidence, not a claimed
    historical start/end guard. Later recorded proofs use retained .d only.
    """
    for entry in proof['roles'].values():
        require(sha(entry['original_output']) == entry['artifact_sha256'],
                'supplement original Cargo output differs')
        require(sha(entry['original_dep_info']) == entry['dep_info_sha256'],
                'supplement differs from actual Cargo dep-info')
