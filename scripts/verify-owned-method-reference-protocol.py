#!/usr/bin/env python3
"""Authenticate a protocol-only javac reference census; never translation/parity."""
import sys
sys.dont_write_bytecode = True
import argparse, base64, json, os, shutil, struct
from pathlib import Path
import checkpoint_support as support
from checkpoint_process import run_child

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, required=True)
    parser.add_argument('--workspace', type=Path, required=True)
    parser.add_argument('--jdk-home', type=Path, required=True)
    parser.add_argument('--source-manifest', type=Path, required=True,
                        help='Existing provenance report containing sources/path/raw_sha256/encoding')
    parser.add_argument('--cli-factories-checkpoint', type=Path,
                        help='Also run the authenticated checkpoint libtest against every original CLI factory')
    args = parser.parse_args()
    root, work, jdk = args.root.resolve(), args.workspace.absolute(), args.jdk_home.resolve()
    if work.exists(): raise RuntimeError('fresh protocol workspace required')
    work.mkdir()
    for name in ('classes', 'empty', 'tmp'): (work / name).mkdir()
    manifest = json.loads(args.source_manifest.read_text())
    files = manifest['sources']
    if not files or len({r['path'] for r in files}) != len(files): raise RuntimeError('invalid source census')
    source = root / 'src/original_java_authority/OwnedBindingAnalysis.java'
    frozen = work / source.name
    shutil.copy2(source, frozen)
    payload = bytearray(struct.pack('>II', 0x4a325332, len(files)))
    for row in files:
        path = Path(row['path']).resolve()
        if support.sha(path) != row['raw_sha256']: raise RuntimeError('pinned input drift: ' + str(path))
        for data in (str(path).encode(), row['encoding'].encode(), path.read_bytes()):
            payload.extend(struct.pack('>I', len(data))); payload.extend(data)
    request = work / 'request.bin'; request.write_bytes(payload)
    protected = support.file_rows([source, frozen, request, args.source_manifest,
        Path(__file__), root / 'scripts/checkpoint_support.py', root / 'scripts/checkpoint_process.py',
        jdk / 'bin/java', jdk / 'bin/javac', jdk / 'lib/modules', jdk / 'release',
        *[Path(r['path']) for r in files]])
    env = {k:v for k,v in os.environ.items() if k not in
           ('JAVA_TOOL_OPTIONS', 'JDK_JAVA_OPTIONS', '_JAVA_OPTIONS', 'CLASSPATH')}
    env.update(LANG='C.UTF-8', LC_ALL='C.UTF-8', TZ='UTC', TMPDIR=str(work / 'tmp'))
    result = {'status':'RUNNING', 'scope':__doc__, 'protected':protected,
              'commands':[], 'host_java_stack':'JDK default', 'external_javac_stack':'8MiB'}
    save = lambda: support.atomic_json(work / 'RESULT.json', result)
    save()
    try:
        for label, command in [
            ('compile-collector', [str(jdk/'bin/javac'), '-J-Xss8m', '-proc:none', '-g:none',
                '-encoding', 'UTF-8', '-classpath', str(work/'empty'), '-sourcepath', str(work/'empty'),
                '-d', str(work/'classes'), str(frozen)]),
            ('owned-packet', ['/bin/bash', '-c', 'exec "$1" -cp "$2" OwnedBindingAnalysis --per-source-v2 "$3" --jvm-result-use-v1 < "$4"',
                'owned-protocol', str(jdk/'bin/java'), str(work/'classes'), str(work/'empty'), str(request)])]:
            support.check_rows(protected, 'protocol inputs')
            if shutil.disk_usage(work).free < 2*2**30: raise RuntimeError('2GiB reserve')
            entry = {'label':label, 'command':command, 'environment':env}
            result['commands'].append(entry); save()
            entry['outcome'] = run_child(command, root, env, work/(label+'.stdout'), work/(label+'.stderr'), 240)
            support.check_rows(protected, 'protocol inputs'); entry['guards_equal'] = True; save()
            if not support.lifecycle_ok(entry['outcome']): raise RuntimeError(label+' failed')
            if label=='compile-collector':
                classes = support.frozen_tree_rows(work/'classes')
                result['compiled_collector'] = classes
                protected.update(support.file_rows([work/'classes'/p for p in classes]))
        rows = []
        sam_targets = []
        for line in (work/'owned-packet.stdout').read_text().splitlines():
            if line.startswith('FUNCTIONAL_SELECTION_V1\t'):
                f=[base64.b64decode(v,validate=True).decode() for v in line.split('\t')[1:]]
                if f[10]=='METHOD_REFERENCE':
                    sam_targets.append({'source':f[0],'expression':f[13],'target_graph':f[18],
                        'target_descriptor':f[19],'sam_raw':f[25],'sam_ground':f[26],
                        'sam_parameters':f[27],'sam_result':f[28]})
            if line.startswith(('FUNCTIONAL_REFERENCE_SELECTION_V1\t','FUNCTIONAL_REFERENCE_SELECTION_V2\t')):
                fields=[base64.b64decode(v,validate=True).decode() for v in line.split('\t')[1:]]
                if len(fields) not in (26,30): raise RuntimeError('reference schema mismatch')
                rows.append({'source':fields[0], 'expression':fields[3], 'qualifier_graph':fields[10],
                    'qualifier_descriptor':fields[11], 'mode':fields[7], 'qualifier_element':fields[8],
                    'member_name':fields[14], 'member_descriptor':fields[15], 'varargs':fields[17],
                    'status':fields[24], 'frontier':fields[25],
                    'parent_name':fields[26] if len(fields)==30 else None,
                    'parent_descriptor':fields[27] if len(fields)==30 else None,
                    'parent_scope':fields[29] if len(fields)==30 else None})
        result.update(status='PASS_PROTOCOL_ONLY_NOT_TRANSLATION_OR_PARITY', references=rows,
                      sources=len(files), sam_targets=sam_targets, selected=sum(r['status']=='SELECTED' for r in rows))
        if args.cli_factories_checkpoint:
            result['status']='RUNNING'
            checkpoint=args.cli_factories_checkpoint.resolve()
            prior=json.loads((checkpoint/'RESULT.json').read_text())
            if prior['status']!='PASS_BOUNDED_CHECKPOINT' or prior.get('final_guards_equal')is not True or prior.get('all_started_children_reaped')is not True:
                raise RuntimeError('factory check requires a passed authenticated checkpoint')
            snapshot=checkpoint/'source'
            source_rows=support.validate_manifest(json.loads((checkpoint/'SOURCE-ROWS.json').read_text()))
            support.check_frozen_tree(snapshot,source_rows)
            if support.sha(snapshot/'src/original_java_authority/OwnedBindingAnalysis.java')!=support.sha(frozen):
                raise RuntimeError('collector differs from checkpoint producer')
            role=prior['roles']['root-libtest'];host=Path(role['path'])
            if support.sha(host)!=role['sha256']:raise RuntimeError('copied libtest host drift')
            protected.update(support.file_rows([host,checkpoint/'RESULT.json',checkpoint/'SOURCE-ROWS.json']))
            result['factory_producer']=role
            test='original_java_authority::functional_selection::method_references::factories::tests::all_pinned_cli_reference_factories_have_actual_original_joins'
            test_env={**env,'JAVA_HOME':str(jdk),'RUST_MIN_STACK':'8388608',
                      'JAVA2RUST_REFERENCE_SOURCE_MANIFEST':str(args.source_manifest.resolve()),
                      'JAVA2RUST_REFERENCE_WORKSPACE':str(work/'rust-corpus')}
            command=[str(host),'--ignored','--exact',test,'--test-threads=1']
            entry={'label':'original-cli-factories','command':command,'environment':test_env}
            result['commands'].append(entry);save()
            support.check_rows(protected,'factory inputs')
            entry['outcome']=run_child(command,snapshot,test_env,work/'original-cli-factories.stdout',work/'original-cli-factories.stderr',240)
            support.check_rows(protected,'factory inputs');support.check_frozen_tree(snapshot,source_rows)
            entry['guards_equal']=True;save()
            if not support.lifecycle_ok(entry['outcome']):raise RuntimeError('original CLI factory joins failed')
            report=work/'rust-corpus/reference-factories.json'
            result['original_cli_factories']={'path':str(report),'sha256':support.sha(report),
                'report':json.loads(report.read_text())}
            if result['original_cli_factories']['report'].get('source_factory_count')!=15:
                raise RuntimeError('checkpoint lacks all15 authenticated compiled Source factories')
            protected.update(support.file_rows([report]))
            result['status']='PASS_PROTOCOL_AND_COMPILED_CLI_FACTORIES_NOT_TRANSLATION_OR_PARITY'
    except BaseException as exc:
        result.update(status='FAIL_PRESERVED', error=repr(exc)); raise
    finally:
        support.check_rows(protected, 'protocol inputs')
        result.update(final_guards_equal=True, all_started_children_reaped=all(
            'outcome' in c and support.lifecycle_ok({**c['outcome'],'exit_code':0}) for c in result['commands']))
        save()
    print(result['status'], 'references',len(rows),'selected',result['selected'])

if __name__=='__main__': main()
