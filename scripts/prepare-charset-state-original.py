#!/usr/bin/env python3
"""Guarded original-JDK Charset state observations; never native translation evidence."""
import sys
sys.dont_write_bytecode = True
import argparse
import os
from pathlib import Path
from checkpoint_support import atomic_json, check_rows, file_rows, lifecycle_ok, sha_bytes
from checkpoint_process import run_child

EXPECTED_STATE = """identity-skip:ISO-8859-1:OK:NullPointerException
identity-skip:US-ASCII:OK:NullPointerException
identity-skip:UTF-8:OK:NullPointerException
utf16:IllegalCharsetNameException:!
order:IllegalCharsetNameException:!:NullPointerException:IllegalCharsetNameException:!:NullPointerException
state:true:true:true:true:true:false:true:true
unmodifiable=true
value:true:false:true:0:false:false
"""


def constructor_expected():
    # These messages are pinned JDK19 implementation observations, not a
    # universal Java-language promise. Encode UTF16 units even for diagnostics.
    def units(text):
        return 'null' if text is None else '[' + ','.join(f'{ord(c):04x}' for c in text) + ']'

    npe = ('java.lang.NullPointerException|message=' +
           units('Cannot invoke "String.length()" because "s" is null') + '|cause=null')

    def illegal(text):
        return ('java.nio.charset.IllegalCharsetNameException|message=' + units(text) +
                '|cause=null|charset=' + units(text) + '|charsetSame=true|messageSame=true')

    def ctor(label, failure=None):
        return ('ctor:' + label + '|' +
                (failure + '|trace=SA' if failure else 'OK|nameSame=true|textSame=true|trace=SAFB'))

    rows = []
    for name in ('ISO-8859-1', 'US-ASCII', 'UTF-8'):
        rows += [ctor('literal-' + name), ctor('dynamic-' + name, npe),
                 ctor('dynamic-illegal-' + name, illegal('!'))]
    rows += [ctor('utf16-literal', illegal('!')), ctor('null-name', npe),
             *(ctor(label) for label in ('null-aliases', 'empty-aliases', 'digit-name',
                                        'later-punctuation'))]
    for i, bad in enumerate(('', '-x', '+x', ':x', '_x', '.x', '\u00e9',
                             'X\u00e9', '\ud800', 'X\udc00', '\0')):
        rows += [ctor('bad-name-' + str(i), illegal(bad)),
                 ctor('bad-alias-' + str(i), illegal(bad))]
    rows += [ctor('alias-null-first', npe), ctor('alias-invalid-first', illegal('!')),
             'order:success|OK|trace=NLSAFB',
             'order:bad-name|' + illegal('!') + '|trace=NLSA',
             'order:null-alias|' + npe + '|trace=NLSA',
             'cause:illegal|initialNull=true|initSame=true|retained=true']
    for label in ('add-existing', 'remove-missing', 'clear', 'addAll-empty',
                  'removeAll-empty', 'retainAll-superset', 'removeIf-false',
                  'iterator-remove-before', 'iterator-remove-after'):
        rows.append('mutation:' + label +
                    '|java.lang.UnsupportedOperationException|message=null|cause=null')
    return '\n'.join(rows) + '\n'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--jdk-home', required=True, type=Path)
    parser.add_argument('--probe', choices=('state', 'constructor', 'accessor'), default='state')
    args = parser.parse_args()
    out = args.out.resolve()
    jdk = args.jdk_home.resolve()
    if out.exists():
        parser.error('output must be fresh')
    root = Path(__file__).resolve().parents[1]
    main_class, expected, nested_class = {
        'state': ('CharsetStateOriginalProbe', EXPECTED_STATE, 'C'),
        'constructor': ('CharsetConstructorOriginalProbe', constructor_expected(), 'C'),
        'accessor': ('CharsetAccessorProbe', '0\n', 'Probe'),
    }[args.probe]
    source = root / 'scripts/corpus-observers' / (main_class + '.java')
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
                   scope='Original JDK Charset preparation, not native execution or parity',
                   probe=args.probe, main_class=main_class,
                   guarded_files=guards, commands=[], expected_stdout_sha256=sha_bytes(expected.encode()))
    class_guards = {}
    output_guards = {}

    def save():
        atomic_json(out / 'RESULT.json', receipt)

    def guard():
        check_rows(guards, 'original preparation input')
        check_rows(output_guards, 'original preparation output')
        if class_guards:
            if file_rows(classes.rglob('*.class')) != class_guards:
                raise RuntimeError('original compiled class census/content drift')

    def run(label, command):
        guard()
        outcome = run_child(command, out, env, out / (label + '.stdout'),
                            out / (label + '.stderr'), 60)
        receipt['commands'].append(dict(label=label, command=command, outcome=outcome))
        output_guards.update(file_rows(out / (label + suffix)
                                      for suffix in ('.stdout', '.stderr')))
        receipt['original_output_files'] = output_guards.copy()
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
                main_class + '.class', main_class + '$' + nested_class + '.class'}:
            raise RuntimeError('unexpected compiled class census')
        receipt['original_classes'] = class_guards
        run('javap', [str(jdk / 'bin/javap'), '-c', '-p', '-s', 'java.nio.charset.Charset'])
        run('java', [str(jdk / 'bin/java'), '-cp', str(classes), main_class])
        observed = (out / 'java.stdout').read_bytes()
        receipt['observed_stdout_sha256'] = sha_bytes(observed)
        if observed != expected.encode() or (out / 'java.stderr').read_bytes():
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
