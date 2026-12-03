#!/usr/bin/env python3
"""Guard default-profile array-clone observation preparation; no translation/parity."""
import sys
sys.dont_write_bytecode = True
import argparse
import base64
from collections import Counter
import json
import os
from pathlib import Path
import shutil
import struct
import checkpoint_support as support
from checkpoint_process import run_child


def rows(path):
    result = []
    for line in path.read_text().splitlines():
        parts = line.split('\t')
        result.append((parts[0], [base64.b64decode(value, validate=True).decode('utf-8') for value in parts[1:]]))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--jdk-home', type=Path, required=True)
    parser.add_argument('--baseline-census', type=Path, required=True)
    parser.add_argument('--expected-baseline-sha256', required=True)
    args = parser.parse_args()
    root, out, jdk = args.root.resolve(), args.out.resolve(), args.jdk_home.resolve()
    if out.exists(): raise RuntimeError('fresh protocol workspace required')
    if support.sha(args.baseline_census) != args.expected_baseline_sha256:
        raise RuntimeError('diagnostic baseline census hash differs')
    baseline = json.loads(args.baseline_census.read_text())
    source = Path(baseline['fixture'])
    if support.sha(source) != baseline['fixture_sha256']: raise RuntimeError('pinned source drift')
    out.mkdir()
    for name in ('classes', 'empty', 'tmp'): (out / name).mkdir()
    helper = root / 'src/original_java_authority/OwnedBindingAnalysis.java'
    frozen = out / helper.name
    shutil.copy2(helper, frozen)
    payload = bytearray(struct.pack('>II', 0x4a325332, 1))
    for blob in (str(source).encode(), b'UTF-8', source.read_bytes()):
        payload.extend(struct.pack('>I', len(blob))); payload.extend(blob)
    request = out / 'request.bin'; request.write_bytes(payload)
    protected = support.file_rows([helper, frozen, source, request, args.baseline_census,
        Path(__file__), root / 'scripts/checkpoint_support.py', root / 'scripts/checkpoint_process.py',
        jdk / 'bin/java', jdk / 'bin/javac', jdk / 'release', jdk / 'lib/modules'])
    env = {k:v for k,v in os.environ.items() if k not in ('JAVA_TOOL_OPTIONS', 'JDK_JAVA_OPTIONS',
        'JDK_JAVAC_OPTIONS', '_JAVA_OPTIONS', 'CLASSPATH', 'LD_PRELOAD', 'LD_AUDIT')}
    env.update(LANG='C.UTF-8', LC_ALL='C.UTF-8', TZ='UTC', TMPDIR=str(out / 'tmp'))
    result = dict(status='RUNNING', native_translation_accepted=False,
        scope=__doc__, profile='unchanged default --per-source-v2; no result-use profile',
        protected=protected, commands=[])
    save = lambda: support.atomic_json(out / 'RESULT.json', result)
    save()
    try:
        for label, command in [
            ('compile-collector', [str(jdk/'bin/javac'), '-J-Xss8m', '-proc:none', '-g:none',
                '-encoding', 'UTF-8', '-classpath', str(out/'empty'), '-sourcepath', str(out/'empty'),
                '-d', str(out/'classes'), str(frozen)]),
            ('default-profile', ['/bin/bash', '-c', 'exec "$1" -cp "$2" OwnedBindingAnalysis --per-source-v2 "$3" < "$4"',
                'owned-array-clone-protocol', str(jdk/'bin/java'), str(out/'classes'), str(out/'empty'), str(request)])]:
            support.check_rows(protected, 'protocol inputs')
            entry = dict(label=label, command=command, environment=env)
            result['commands'].append(entry); save()
            entry['outcome'] = run_child(command, root, env, out/(label+'.stdout'), out/(label+'.stderr'), 240)
            support.check_rows(protected, 'protocol inputs'); entry['guards_equal'] = True
            if not support.lifecycle_ok(entry['outcome']): raise RuntimeError(label+' failed')
            if label == 'compile-collector':
                classes = support.frozen_tree_rows(out/'classes')
                result['compiled_collector'] = classes
                protected.update(support.file_rows([out/'classes'/name for name in classes]))
            save()
        observed = rows(out/'default-profile.stdout')
        summary = [fields for kind,fields in observed if kind == 'SUMMARY']
        dependencies = [fields for kind,fields in observed if kind == 'DEPENDENCY']
        if summary != [['1', str(len(dependencies)), '0']]: raise RuntimeError('source/dependency/error census differs')
        sources = [fields for kind,fields in observed if kind == 'SOURCEv2']
        if len(sources) != 1 or sources[0][0] != source.as_uri() or sources[0][1] != support.sha(source):
            raise RuntimeError('SOURCEv2 source provenance differs')
        expected_text = __import__('hashlib').sha256(source.read_text().encode('utf-16le')).hexdigest()
        if sources[0][2:] != [expected_text, 'UTF-8']: raise RuntimeError('decoded source/codec differs')
        warnings = [fields for kind,fields in observed if kind == 'DIAGNOSTIC']
        if len(warnings) != len(baseline['module_null_targets']) or any(fields[:2] !=
            ['WARNING', 'java2rust.array.clone.executable-owner-declined'] for fields in warnings):
            raise RuntimeError('finite array-clone decline diagnostics differ')
        type_kinds = {row['kind'] for row in baseline['all_type_and_return_operands']}
        actual = [dict(kind=kind, fields=fields) for kind,fields in observed if kind in type_kinds]
        if actual != baseline['all_type_and_return_operands']:
            raise RuntimeError('existing TYPE/return/executable observations changed')
        expected_counts = dict(baseline['record_kind_counts']); expected_counts['DIAGNOSTIC'] = len(warnings)
        if dict(Counter(kind for kind,_ in observed)) != expected_counts:
            raise RuntimeError('source/callable/type/dependency record census changed')
        # Every module-null site was a real compiler intrinsic in the pinned
        # diagnostic census. None becomes an ordinary executable class edge.
        result.update(status='PASS_DEFAULT_PROTOCOL_PREPARATION_NOT_TRANSLATION_OR_PARITY',
            summary=summary, retained_diagnostics=warnings, all_type_and_return_operands=actual,
            module_null_census=baseline['module_null_targets'], record_kind_counts=expected_counts,
            source_census_preserved=True, existing_profile_and_type_rows_unchanged=True)
    except BaseException as error:
        result.update(status='FAIL_PRESERVED', error=repr(error))
    finally:
        try:
            support.check_rows(protected, 'final protocol inputs')
            result['final_guards_equal'] = True
        except BaseException as error:
            result.update(status='FAIL_PRESERVED', final_guards_equal=False, final_guard_error=repr(error))
        result['all_started_children_reaped'] = all(entry.get('outcome', {}).get('direct_child_reaped') is True
            and all(child.get('terminal_reaped') is True for child in entry['outcome']['cleanup']) for entry in result['commands'])
        save()
    print(result['status'])
    if result.get('error'): print(result['error'])
    return 0 if result['status'].startswith('PASS_') else 1


if __name__ == '__main__':
    raise SystemExit(main())
