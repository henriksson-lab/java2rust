#!/usr/bin/env python3
"""Guarded original-JDK Charset state observations; never native translation evidence."""
import sys
sys.dont_write_bytecode = True
import argparse
import os
from pathlib import Path
from checkpoint_support import atomic_json, check_rows, file_rows, lifecycle_ok, sha_bytes
from checkpoint_process import run_child

EXPECTED = """identity-skip:ISO-8859-1:OK:NullPointerException
identity-skip:US-ASCII:OK:NullPointerException
identity-skip:UTF-8:OK:NullPointerException
utf16:IllegalCharsetNameException:!
order:IllegalCharsetNameException:!:NullPointerException:IllegalCharsetNameException:!:NullPointerException
state:true:true:true:true:true:false:true:true
unmodifiable=true
value:true:false:true:0:false:false
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--jdk-home', required=True, type=Path)
    args = parser.parse_args()
    out = args.out.resolve()
    jdk = args.jdk_home.resolve()
    if out.exists():
        parser.error('output must be fresh')
    root = Path(__file__).resolve().parents[1]
    source = root / 'scripts/corpus-observers/CharsetStateOriginalProbe.java'
    inputs = [source, Path(__file__), root / 'scripts/checkpoint_support.py',
              root / 'scripts/checkpoint_process.py', jdk / 'release', jdk / 'lib/modules',
              jdk / 'lib/server/libjvm.so', jdk / 'lib/libjava.so', jdk / 'lib/libjli.so',
              *(jdk / 'bin' / name for name in ('java', 'javac', 'javap'))]
    guards = file_rows(inputs)
    env = {k: v for k, v in os.environ.items() if k not in (
        'JAVA_TOOL_OPTIONS', 'JDK_JAVA_OPTIONS', 'JDK_JAVAC_OPTIONS', '_JAVA_OPTIONS',
        'CLASSPATH', 'LD_PRELOAD', 'LD_AUDIT')}
    env.update(JAVA_HOME=str(jdk), LANG='C.UTF-8', LC_ALL='C.UTF-8', TZ='UTC')
    out.mkdir(parents=True)
    classes = out / 'classes'
    classes.mkdir()
    receipt = dict(status='RUNNING_ORIGINAL_JAVA_ONLY', native_translation_accepted=False,
                   scope='Original JDK constructor/state preparation, not native execution or parity',
                   guarded_files=guards, commands=[], expected_stdout_sha256=sha_bytes(EXPECTED.encode()))
    class_guards = {}

    def save():
        atomic_json(out / 'RESULT.json', receipt)

    def guard():
        check_rows(guards, 'original preparation input')
        if class_guards:
            if file_rows(classes.rglob('*.class')) != class_guards:
                raise RuntimeError('original compiled class census/content drift')

    def run(label, command):
        guard()
        outcome = run_child(command, out, env, out / (label + '.stdout'),
                            out / (label + '.stderr'), 60)
        receipt['commands'].append(dict(label=label, command=command, outcome=outcome))
        save()
        guard()
        if not lifecycle_ok(outcome):
            raise RuntimeError(label + ' failed')

    save()
    try:
        run('javac', [str(jdk / 'bin/javac'), '-proc:none', '-g:none', '-encoding', 'UTF-8',
                      '-d', str(classes), str(source)])
        class_guards = file_rows(classes.rglob('*.class'))
        if {Path(p).name for p in class_guards} != {
                'CharsetStateOriginalProbe.class', 'CharsetStateOriginalProbe$C.class'}:
            raise RuntimeError('unexpected compiled class census')
        receipt['original_classes'] = class_guards
        run('javap', [str(jdk / 'bin/javap'), '-c', '-p', 'java.nio.charset.Charset'])
        run('java', [str(jdk / 'bin/java'), '-cp', str(classes), 'CharsetStateOriginalProbe'])
        observed = (out / 'java.stdout').read_bytes()
        receipt['observed_stdout_sha256'] = sha_bytes(observed)
        if observed != EXPECTED.encode() or (out / 'java.stderr').read_bytes():
            raise RuntimeError('original observations differ from reviewed state contract')
        receipt['status'] = 'PASS_ORIGINAL_JAVA_ONLY_NOT_NATIVE'
    except BaseException as error:
        receipt.update(status='FAIL_PRESERVED_NOT_NATIVE', error=repr(error))
    finally:
        try:
            guard()
            receipt['final_guards_equal'] = True
        except BaseException as error:
            receipt.update(status='FAIL_PRESERVED_NOT_NATIVE', guard_error=repr(error),
                           final_guards_equal=False)
        receipt['all_started_children_reaped'] = all(
            c['outcome'].get('direct_child_reaped') is True
            and all(row.get('terminal_reaped') is True for row in c['outcome'].get('cleanup', []))
            for c in receipt['commands'])
        save()
    print(receipt['status'])
    return 0 if receipt['status'].startswith('PASS_') else 1


if __name__ == '__main__':
    raise SystemExit(main())
