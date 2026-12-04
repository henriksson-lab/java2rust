#!/usr/bin/env python3
"""Authenticate declaration ConstantValue preparation; no translation or parity."""
import sys
sys.dont_write_bytecode = True
import argparse
import base64
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import checkpoint_support as support
from checkpoint_process import run_child

CHANNEL = {'DECLARED_FIELD_CONSTANT_V1', 'DECLARED_FIELD_CONSTANT_EPOCH_V1'}
PROOF = 'PUBLIC_JAVAC_DECLARED_FIELD_CONSTANT_V1'
PIN = '965109705c5236b05011e1c45f47d991abfa521e'
FILES = ['binary/Hex.java', 'binary/package-info.java', 'CharEncoding.java',
         'BinaryEncoder.java', 'BinaryDecoder.java', 'Encoder.java', 'Decoder.java',
         'EncoderException.java', 'DecoderException.java', 'package-info.java']


def decode(path):
    return [(parts[0], [base64.b64decode(value, validate=True).decode('utf-8')
                       for value in parts[1:]])
            for line in path.read_text().splitlines() if (parts := line.split('\t'))]


def payload(paths):
    result = bytearray(struct.pack('>II', 0x4a325332, len(paths)))
    for path in paths:
        for blob in (str(path.resolve()).encode(), b'UTF-8', path.read_bytes()):
            result.extend(struct.pack('>I', len(blob))); result.extend(blob)
    return result


def validate_channel(rows, paths):
    fields = [f for k, f in rows if k == 'DECLARED_FIELD_CONSTANT_V1']
    epochs = [f for k, f in rows if k == 'DECLARED_FIELD_CONSTANT_EPOCH_V1']
    assert len(epochs) == 1 and len(epochs[0]) == 5
    epoch = epochs[0]
    assert epoch[:3] == [str(len(paths)), str(len(fields)), '0'] and epoch[4] == PROOF
    expected = {p.resolve().as_uri(): p.read_text() for p in paths}
    counts = dict((uri, int(count)) for uri, count in
                  (row.split('\t') for row in epoch[3].splitlines()))
    assert set(counts) == set(expected) and sum(counts.values()) == len(fields)
    seen = set()
    for f in fields:
        assert len(f) == 22 and f[21] == PROOF
        source = expected[f[0]].encode('utf-16le')
        for at in (1, 8, 16):
            if at == 16 and f[at:at+3] == ['', '', '']: continue
            start, end = int(f[at]), int(f[at+1])
            assert 0 <= start < end and source[start*2:end*2].decode('utf-16le') == f[at+2]
        identity = tuple(f[i] for i in (0, 1, 2, 8, 9, 11))
        assert identity not in seen; seen.add(identity)
        assert f[19] == 'NONE' or 'FINAL' in f[13].split(',')
        assert f[19] != 'NONE' or f[20] == ''
    assert Counter(f[0] for f in fields) == Counter({uri: n for uri, n in counts.items() if n})
    return fields


def compare_independent(fields, census):
    independent = [row for row in census['explicit_rows'] if row['kind'] == 'field']
    assert census['analyze_success'] and census['metadata_valid'] and len(fields) == len(independent)
    remaining = {(row['owner_binary'], row['name']): row for row in independent}
    for f in fields:
        row = remaining.pop((f[4], f[11]))
        assert f[12] == row['erased_descriptor']
        assert list(filter(None, f[13].lower().split(','))) == row['effective_modifiers']
        assert [int(f[8]), int(f[9])] == [row['span']['start_utf16'], row['span']['end_utf16']]
        constant = row['constant_value']
        if constant is None: assert f[19:21] == ['NONE', '']
        elif f[19] == 'STRING': assert f[20] == constant.encode('utf-16be', 'surrogatepass').hex()
        elif f[19] == 'J' or f[19] == 'I': assert int(f[20]) == constant
    assert not remaining


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--jdk-home', type=Path, required=True)
    args = parser.parse_args()
    root, out, jdk = args.root.resolve(), args.out.resolve(), args.jdk_home.resolve()
    assert not out.exists(), 'fresh protocol workspace required'
    out.mkdir()
    for name in ('new', 'old', 'census', 'empty', 'tmp'): (out/name).mkdir()
    helper = root/'src/original_java_authority/OwnedBindingAnalysis.java'
    shutil.copy2(helper, out/'new/OwnedBindingAnalysis.java')
    old = subprocess.check_output(['git', 'show', 'HEAD:src/original_java_authority/OwnedBindingAnalysis.java'], cwd=root)
    (out/'old/OwnedBindingAnalysis.java').write_bytes(old)
    shutil.copy2(root/'scripts/SourceDeclarationCensus.java', out/'census/SourceDeclarationCensus.java')
    checkout = root/'.tmp/corpus-sweep-candidates/commons-codec-1.17.1'
    assert subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=checkout, text=True).strip() == PIN
    packets = {}
    production = []
    for relative in FILES:
        original = checkout/'src/main/java/org/apache/commons/codec'/relative
        blob = subprocess.check_output(['git', 'show', PIN+':src/main/java/org/apache/commons/codec/'+relative], cwd=checkout)
        assert original.read_bytes() == blob, 'pinned Java differs'
        target = out/'packets/hex/src/org/apache/commons/codec'/relative
        target.parent.mkdir(parents=True, exist_ok=True); target.write_bytes(blob); production.append(original)
    packets['hex'] = sorted((out/'packets/hex/src').rglob('*.java'))
    ranking = root/'.tmp/commons-statistics-1.3-src'
    ranking_pin = '2937eb2e711483d8ea9dc216af45c16fd0066b77'
    assert subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ranking, text=True).strip() == ranking_pin
    for name in ('NaNStrategy', 'TiesStrategy'):
        relative = 'commons-statistics-ranking/src/main/java/org/apache/commons/statistics/ranking/'+name+'.java'
        original = ranking/relative
        blob = subprocess.check_output(['git', 'show', ranking_pin+':'+relative], cwd=ranking)
        assert original.read_bytes() == blob, 'pinned Ranking Java differs'
        target = out/'packets/ranking-enums/src/org/apache/commons/statistics/ranking'/(name+'.java')
        target.parent.mkdir(parents=True, exist_ok=True); target.write_bytes(blob); production.append(original)
    packets['ranking-enums'] = sorted((out/'packets/ranking-enums/src').rglob('*.java'))
    focused = {
        'constants/Constants.java': r'''package constants;
public class Constants {
 public static final int UNUSED=17, SECOND=23;
 public static final int TERNARY=true?7:9;
 public static final String TEXT="literal", EMPTY="", RAW="\ud800\u0000", PAIRED="\ud83d\ude00";
 public static final Integer BOXED=3;
 public static final String RUNTIME=String.valueOf(1);
 public static final float NEGATIVE_ZERO=-0.0f;
 public static final double NAN=0.0/0.0, INFINITY=1.0/0.0;
 public final int INSTANCE=5;
 public int mutable=6;
}
''',
        'constants/Imported.java': '''package constants;
import static constants.Constants.UNUSED;
public class Imported {static final int COPY=UNUSED; static final String TERNARY=false?"left":"right";}
''',
        'constants/Defaults.java': '''package constants;
interface Defaults { int IMPLICIT=31; String NAME="interface"; }
'''}
    for name, text in focused.items():
        target = out/'packets/focused/src'/name; target.parent.mkdir(parents=True, exist_ok=True); target.write_text(text)
    packets['focused'] = sorted((out/'packets/focused/src').rglob('*.java'))
    scoped = out/'packets/scopes/src/Scopes.java'; scoped.parent.mkdir(parents=True)
    scoped.write_text('''record RecordScope(int component) {static final int STATIC=11;}
enum EnumScope { A; static final String NAME="enum"; }
class Scopes { int field=1; static Object factory(){class Local {final int local=2;}return new Object(){final int anonymous=3;};}}
''')
    packets['scopes'] = [scoped]
    for label, paths in packets.items():
        (out/'packets'/label/'request.bin').write_bytes(payload(paths))
    protected_paths = [helper, root/'src/original_java_authority.rs', root/'src/original_java_authority/source_constants.rs',
        root/'src/original_java_authority/field_selection.rs', root/'scripts/SourceDeclarationCensus.java', Path(__file__),
        root/'scripts/checkpoint_support.py', root/'scripts/checkpoint_process.py', jdk/'bin/java', jdk/'bin/javac',jdk/'release',jdk/'lib/modules',
        *production, *(out/name/file for name,file in [('new','OwnedBindingAnalysis.java'),('old','OwnedBindingAnalysis.java'),('census','SourceDeclarationCensus.java')]),
        *(p for paths in packets.values() for p in paths), *(out/'packets'/label/'request.bin' for label in packets)]
    protected = support.file_rows(protected_paths)
    env = {k:v for k,v in os.environ.items() if k not in ('JAVA_TOOL_OPTIONS','JDK_JAVA_OPTIONS','JDK_JAVAC_OPTIONS','_JAVA_OPTIONS','CLASSPATH','LD_PRELOAD','LD_AUDIT')}
    env.update(LANG='C.UTF-8', LC_ALL='C.UTF-8', TZ='UTC', TMPDIR=str(out/'tmp'))
    result = dict(status='RUNNING', native_translation_accepted=False, profile='unchanged default --per-source-v2',
        new_type_or_return_eligibility=False, protected=protected, commands=[], packets={})
    save = lambda: support.atomic_json(out/'RESULT.json', result)
    def run(label, command):
        support.check_rows(protected, 'protocol inputs')
        entry = dict(label=label, command=command, environment=env); result['commands'].append(entry); save()
        entry['outcome'] = run_child(command, root, env, out/(label+'.stdout'), out/(label+'.stderr'), 240)
        support.check_rows(protected, 'protocol inputs'); entry['guards_equal'] = True; save()
        assert support.lifecycle_ok(entry['outcome']), label+' failed'
    try:
        for label in ('new','old','census'):
            source = out/label/('SourceDeclarationCensus.java' if label=='census' else 'OwnedBindingAnalysis.java')
            run('compile-'+label,[str(jdk/'bin/javac'),'-J-Xss8m','-proc:none','-g:none','-encoding','UTF-8','-d',str(out/label),str(source)])
            protected.update(support.file_rows(list((out/label).rglob('*.class'))))
        for label, paths in packets.items():
            for version in ('old','new'):
                request=out/'packets'/label/'request.bin'
                run(label+'-'+version,['/bin/bash','-c','exec "$1" -cp "$2" OwnedBindingAnalysis --per-source-v2 "$3" < "$4"','owned-source-constants',str(jdk/'bin/java'),str(out/version),str(out/'empty'),str(request)])
            old_rows=decode(out/(label+'-old.stdout')); new_rows=decode(out/(label+'-new.stdout'))
            assert [(k,f) for k,f in new_rows if k not in CHANNEL] == old_rows, label+' old TYPE/return/executable/profile records changed'
            fields=validate_channel(new_rows,paths)
            census_path=out/'packets'/label/'independent-census.json'
            run(label+'-census',[str(jdk/'bin/java'),'-cp',str(out/'census'),'SourceDeclarationCensus',str(out/'packets'/label/'src'),str(census_path)])
            independent=json.loads(census_path.read_text()); compare_independent(fields,independent)
            info=dict(source_count=len(paths), field_count=len(fields), record_counts=dict(Counter(k for k,f in new_rows)),
                declaration_constants=fields, independent_field_census_matches=True, all_old_rows_identical=True)
            if label=='hex':
                assert len(fields)==13
                relevant=[f for f in fields if 'STATIC' in f[13].split(',') and 'FINAL' in f[13].split(',') and (f[12] in ('Z','B','S','C','I','J','F','D','Ljava/lang/String;'))]
                assert len(relevant)==9 and sum(f[19]!='NONE' for f in fields)==2
                info.update(static_final_primitive_string_count=9, actual_constant_value_count=2)
            if label=='ranking-enums':
                assert len(fields)==10
                assert all(f[14:16]==['ENUM_CONSTANT','ENUM_CONSTANT'] and f[19:21]==['NONE',''] for f in fields)
                assert all(f[7]=='ENUM' and f[13]=='FINAL,PUBLIC,STATIC' for f in fields)
                assert {f[11] for f in fields}=={'MINIMAL','MAXIMAL','REMOVED','FIXED','FAILED','SEQUENTIAL','MINIMUM','MAXIMUM','AVERAGE','RANDOM'}
                info.update(commit=ranking_pin, all_ten_enum_declarations_retained=True,
                    all_ten_explicit_not_constant=True, no_invented_initializer_spans=True)
            if label=='focused':
                values={f[4]+'.'+f[11]:(f[19],f[20]) for f in fields}
                assert values['constants.Constants.RAW']==('STRING','d8000000')
                assert values['constants.Constants.PAIRED']==('STRING','d83dde00')
                assert values['constants.Constants.NEGATIVE_ZERO']==('F','80000000')
                assert values['constants.Constants.NAN']==('D','fff8000000000000')
                assert values['constants.Constants.BOXED']==('NONE','')
                assert values['constants.Constants.RUNTIME']==('NONE','')
                assert values['constants.Imported.COPY']==('I','17')
            if label=='scopes':
                assert any(f[15]=='RECORD_COMPONENT_FIELD' for f in fields)
                assert any(f[15]=='ENUM_CONSTANT' for f in fields)
                assert any(f[6]=='LOCAL' for f in fields) and any(f[6]=='ANONYMOUS' for f in fields)
                info['unsupported_raw_product_scopes_retained']=['RECORD_COMPONENT_FIELD','LOCAL','ANONYMOUS']
                info['supported_enum_declaration_rows_retained']=sum(f[15]=='ENUM_CONSTANT' for f in fields)
            result['packets'][label]=info;save()
        result['status']='PASS_DECLARATION_CONSTANT_PROTOCOL_PREPARATION_NOT_TRANSLATION_OR_PARITY'
    except BaseException as error:
        result.update(status='FAIL_PRESERVED',error=repr(error),traceback=__import__('traceback').format_exc())
    finally:
        try: support.check_rows(protected,'final protocol inputs'); result['final_guards_equal']=True
        except BaseException as error: result.update(status='FAIL_PRESERVED',final_guards_equal=False,final_guard_error=repr(error))
        result['all_started_children_reaped']=all(entry.get('outcome',{}).get('direct_child_reaped') is True and all(child.get('terminal_reaped') is True for child in entry['outcome']['cleanup']) for entry in result['commands'])
        save()
    print(result['status'])
    if result.get('error'): print(result['error'])
    return 0 if result['status'].startswith('PASS_') else 1

if __name__=='__main__': raise SystemExit(main())
