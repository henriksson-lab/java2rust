#!/usr/bin/env python3
"""Frozen normal-producer Native contract batches; never whole CLI acceptance.

Uses the common source/normal-role/dep-info/lifecycle infrastructure. Large build
outputs and standalone hosts may be placed on a separate writable filesystem.
"""
import sys
sys.dont_write_bytecode = True
import argparse
import json
import os
from pathlib import Path
import shutil
from checkpoint_support import (freeze, sha, atomic_json, check_frozen_tree,
    cargo_records, verdict, lifecycle_ok, source_paths, relative_rows, catalogue)
from checkpoint_process import run_child
from jvm_component_dep_info import capture_proof, recreate_proof

ROOT = Path(__file__).resolve().parents[1]
COHORTS = {
    'process-locale-state': {
        'date_environment_runtime_contracts': None,
    },
    'process-locale': {
        'date_environment_runtime_contracts': None,
        'native_fixed_date_converter_contracts': None,
    },
    'provider-results': {
        'external_original_reference_runtime_contracts': None,
        'header_original_reference_contracts': ['original_header_original_reference_standalone'],
    },
}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--build-root', type=Path, required=True)
    parser.add_argument('--cohort', choices=COHORTS, required=True)
    parser.add_argument('--reuse-producer', type=Path, help='Authenticated normal pair; only reviewed test/recipe changes permitted')
    args = parser.parse_args()
    work = args.out.resolve(); build = args.build_root.resolve()
    if work.exists() or build.exists() or work == build or work.is_relative_to(build) or build.is_relative_to(work):
        parser.error('evidence and build directories must be distinct and fresh')
    reserve = 2 * 1024**3
    if shutil.disk_usage(ROOT).free < reserve + 180 * 1024**2 or shutil.disk_usage(build.parent).free < reserve + (400 if args.reuse_producer else 1100) * 1024**2:
        parser.error('insufficient space for frozen sources and one normal compilation with 2GiB reserve')
    work.mkdir(parents=True); build.mkdir(parents=True)
    for name in ('hosts', 'tmp'): (build / name).mkdir()
    source = work / 'source'; manifest = freeze(ROOT, source)
    atomic_json(work / 'SOURCE-ROWS.json', manifest)
    tc = Path('/home/mahogny/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin')
    tools = {str(tc / name): sha(tc / name) for name in ('cargo', 'rustc')}
    env = {k:v for k,v in os.environ.items() if not k.startswith(('JAVA2RUST_', 'NEW_JAVA2RUST_', 'CARGO_', 'RUST', 'RNG_'))
           and k not in ('JAVA_TOOL_OPTIONS', 'JDK_JAVA_OPTIONS', 'JDK_JAVAC_OPTIONS', '_JAVA_OPTIONS', 'CLASSPATH', 'LD_PRELOAD', 'LD_AUDIT')}
    env.update(PATH=f'{tc}:/usr/bin:/bin', CARGO=str(tc/'cargo'), RUSTC=str(tc/'rustc'),
        CARGO_MANIFEST_DIR=str(source), CARGO_HOME=str(ROOT/'.tmp/commons-sweep/s41/a99-numbers-complete-execution-cache-C-preparation/cargo-home'),
        CARGO_TARGET_DIR=str(build/'target'), CARGO_NET_OFFLINE='true', CARGO_INCREMENTAL='0', CARGO_BUILD_JOBS='4',
        CARGO_PROFILE_DEV_OPT_LEVEL='1', CARGO_PROFILE_DEV_DEBUG='0', CARGO_PROFILE_DEV_DEBUG_ASSERTIONS='true',
        CARGO_PROFILE_DEV_OVERFLOW_CHECKS='true', TMPDIR=str(build/'tmp'), RUST_MIN_STACK='8388608',
        PYTHONDONTWRITEBYTECODE='1', LANG='C.UTF-8', LC_ALL='C.UTF-8', TZ='UTC')
    result = dict(status='RUNNING', whole_cli_accepted=False, cohort=args.cohort,
        source=str(source), build_root=str(build), tools=tools, environment=env,
        roles={}, hosts={}, commands=[])
    proof = None
    proof_source = source; proof_log = work/'build.stdout'; old_manifest = None; provenance_inputs = {}
    dependency_dir=build/'target/debug/deps'
    def save(): atomic_json(work/'RESULT.json', result)
    def guard():
        check_frozen_tree(source, manifest)
        if relative_rows(ROOT, source_paths(ROOT)) != manifest: raise RuntimeError('root source changed')
        for path,digest in tools.items():
            if sha(path) != digest: raise RuntimeError('tool changed: '+path)
        for row in [*result['roles'].values(), *result['hosts'].values()]:
            if sha(row['path']) != row['sha256']: raise RuntimeError('artifact changed')
        for path,digest in provenance_inputs.items():
            if sha(path)!=digest:raise RuntimeError('producer provenance changed: '+path)
        if old_manifest is not None:check_frozen_tree(proof_source,old_manifest)
        if proof and not recreate_proof(proof,result['roles'],proof_log,proof_source,[]):
            raise RuntimeError('compiled dependency proof changed')
        if proof and args.reuse_producer:
            for role in proof['roles'].values():
                for path,digest in role['dependencies'].items():
                    relative=Path(path).relative_to(proof_source)
                    if sha(source/relative)!=digest or sha(ROOT/relative)!=digest:raise RuntimeError('current compiled input differs: '+str(relative))
    def run(label, command, timeout=1200):
        guard(); outcome=run_child(command,source,env,work/(label+'.stdout'),work/(label+'.stderr'),timeout)
        entry=dict(label=label,command=command,outcome=outcome);result['commands'].append(entry)
        guard();entry['guards_equal']=True;save()
        if not lifecycle_ok(outcome):raise RuntimeError(label+' failed')
        return entry
    save()
    try:
        if args.reuse_producer:
            old=args.reuse_producer.resolve()
            old_result=json.loads((old/'RESULT.json').read_text())
            if not any(c['label']=='build' and lifecycle_ok(c['outcome']) for c in old_result['commands']):
                raise RuntimeError('reused checkpoint has no successful ordinary build')
            for path,digest in old_result['tools'].items():
                if tools.get(path)!=digest or sha(path)!=digest:raise RuntimeError('producer toolchain differs')
            proof=json.loads((old/'DEP-INFO-PROOF.json').read_text());proof_source=Path(proof['source_root']);proof_log=old/'build.stdout'
            old_manifest=json.loads((old/'SOURCE-ROWS.json').read_text())
            allowed={'tests/common/mod.rs','tests/external_original_reference_runtime_contracts.rs',
                'tests/date_environment_runtime_contracts.rs','scripts/verify-native-url-runtime.py',
                'scripts/verify-native-translator-contracts.py'}
            delta={rel for rel in set(old_manifest)|set(manifest) if old_manifest.get(rel)!=manifest.get(rel)}
            if not delta<=allowed:raise RuntimeError('producer reuse has unreviewed source changes: '+str(sorted(delta)))
            result['roles']=json.loads((old/'ROLES.json').read_text())
            for name in ['RESULT.json','SOURCE-ROWS.json','ROLES.json','DEP-INFO-PROOF.json','build.stdout']:
                path=old/name;provenance_inputs[str(path)]=sha(path)
            library=Path(result['roles']['regular-rlib']['path'])
            dependency_dir=library.parent if library.parent.name=='deps' else library.parent/'deps'
            result['producer_reuse']=dict(checkpoint=str(old),source=str(proof_source),reviewed_delta=sorted(delta),provenance=provenance_inputs)
            guard();atomic_json(work/'ROLES.json',result['roles']);atomic_json(work/'DEP-INFO-PROOF.json',proof)
        else:
            run('build',[str(tc/'cargo'),'build','--offline','--locked','--lib','--bin','new-java2rust','--message-format=json'],1800)
            records=cargo_records(work/'build.stdout')
            for role,kind in [('cli',['bin']),('regular-rlib',['lib'])]:
                selected=[r for r in records if Path(r['manifest_path'])==source/'Cargo.toml' and r['target']['kind']==kind and r['profile']['test'] is False]
                if len(selected)!=1:raise RuntimeError('normal artifact role missing/ambiguous: '+role)
                record=selected[0]
                if record['profile']['opt_level']!='1' or record['profile']['debuginfo']!=0:raise RuntimeError('normal profile differs')
                path=record['executable'] if role=='cli' else next(p for p in record['filenames'] if p.endswith('.rlib'))
                result['roles'][role]=dict(path=path,sha256=sha(path),cargo_artifact=record,cargo_json_sha256=sha(work/'build.stdout'))
            proof=capture_proof(result['roles'],work/'build.stdout',source,[],work/'dep-info')
            atomic_json(work/'DEP-INFO-PROOF.json',proof);atomic_json(work/'ROLES.json',result['roles'])
        cli=result['roles']['cli']['path'];env.update({'CARGO_BIN_EXE_new-java2rust':cli,'CARGO_BIN_EXE_new_java2rust':cli})
        result['environment']=env
        for name, selection in COHORTS[args.cohort].items():
            host=build/'hosts'/name
            command=[str(tc/'rustc'),'--edition=2024','--test',str(source/'tests'/(name+'.rs')),
                '--crate-name',name,'--extern','new_java2rust='+result['roles']['regular-rlib']['path'],
                '-L','dependency='+str(dependency_dir),'-C','debuginfo=0','-C','debug-assertions=on',
                '-C','overflow-checks=on','-o',str(host)]
            for dependency in ('tree_sitter','tree_sitter_rust'):
                choices=list(dependency_dir.glob('lib'+dependency+'-*.rlib'))
                if len(choices)!=1:raise RuntimeError('missing/ambiguous standalone syntax dependency: '+dependency)
                command+=['--extern',dependency+'='+str(choices[0])]
            run(name+'-build',command)
            result['hosts'][name]=dict(path=str(host),sha256=sha(host));save()
            run(name+'-list',[str(host),'--list'])
            names=catalogue((work/(name+'-list.stdout')).read_text())
            wanted=names if selection is None else selection
            if not wanted or not set(wanted)<=set(names):raise RuntimeError('contract census changed: '+name)
            if name=='external_original_reference_runtime_contracts' and len(wanted)!=4:raise RuntimeError('provider contract census changed')
            entry=run(name,[str(host),'--exact',*wanted,'--nocapture','--test-threads=1'])
            entry['verdict']=verdict((work/(name+'.stdout')).read_text(),wanted);save()
            if not entry['verdict']['exact_nonzero_pass']:raise RuntimeError('contract verdict failed: '+name)
        result['status']='PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE'
    except BaseException as error:
        result.update(status='FAIL_PRESERVED',error=repr(error))
    finally:
        try:guard();result['final_guards_equal']=True
        except BaseException as error:result.update(status='FAIL_PRESERVED',final_guard_error=repr(error))
        result['all_started_children_reaped']=all(c['outcome']['direct_child_reaped'] for c in result['commands']);save()
    print(json.dumps({k:result.get(k) for k in ('status','error','final_guards_equal','all_started_children_reaped')},indent=2))
    return 0 if result['status']=='PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE' else 1

if __name__=='__main__':raise SystemExit(main())
