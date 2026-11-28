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
    'native-reflection-production': {
        'native_reflection_production_contracts': None,
        'native_reflection_scope_contracts': None,
        'header_original_reference_contracts': ['original_header_original_reference_standalone'],
        'assignment_result_header_contracts': ['assignment_results_preserve_converted_callback_header_standalone'],
        'native_url_production_contracts': None,
        'numbers_contracts': [
            'class_initializer_guard_does_not_discard_a_fallible_body_result',
            'anonymous_adapters_call_the_lexical_static_owner_not_rust_self',
        ],
        'csv_enum_reflection_contracts': ['enum_reflection_preserves_initialization_arrays_and_original_constants'],
        'source_static_imports': ['assembled_static_imports_execute_source_bodies_instead_of_facades'],
    },
    'native-url-production': {
        'external_original_reference_runtime_contracts': None,
        'header_original_reference_contracts': ['original_header_original_reference_standalone'],
        'facade_null_invocation_contracts': None,
        'native_url_production_contracts': None,
        'runtime_assets': ['url_bundle_contains_only_its_production_dependency_closure',
            'url_requirements_export_one_owner_for_both_cargo_packages',
            'copied_producer_exports_self_contained_url_dependency_and_refuses_existing_destination',
            'portable_url_and_direct_case_dependency_compile_from_one_export_tree',
            'exact_stdlib_functional_helper_compiles_and_runs_with_url_transitive_dependency',
            'generated_consumer_admits_each_required_runtime_once'],
        'native_process_bootstrap_contracts': None,
    },
    'process-bootstrap': {
        'native_process_bootstrap_contracts': None,
        'date_environment_runtime_contracts': None,
        'native_fixed_date_converter_contracts': None,
    },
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

# Continue only the remaining preservation hosts after a recipe-only repair;
# this is not a substitute for the complete production cohort.
COHORTS['native-reflection-preservation-tail'] = {
    name: COHORTS['native-reflection-production'][name]
    for name in ('numbers_contracts', 'csv_enum_reflection_contracts', 'source_static_imports')
}
COHORTS['native-reflection-static-import-preservation'] = {
    'source_static_imports': COHORTS['native-reflection-production']['source_static_imports'],
}
COHORTS['native-late-empty-header'] = {
    'native_reflection_production_contracts': [
        'late_empty_source_constructor_shares_inherited_state_through_parent_and_object_aliases',
    ],
}
COHORTS['native-late-empty-header-runtime'] = COHORTS['native-late-empty-header']
COHORTS['native-late-empty-header-preservation'] = {
    **COHORTS['native-reflection-production'],
    'object_equality_contracts': ['generic_constructor_field_and_erased_return_share_a_reference_contract'],
    'csv_erased_storage_contracts': ['erased_array_producers_retain_the_original_owner_through_fields_and_returns'],
    'sampling_value_contracts': ['retained_array_field_can_lend_its_existing_handle_to_a_constructor'],
    'source_interface_self_view_contracts': ['inherited_defaults_lend_the_original_object_and_callbacks_keep_its_state'],
}
COHORTS['native-late-empty-header-preservation-tail'] = {
    name: COHORTS['native-late-empty-header-preservation'][name]
    for name in ('csv_erased_storage_contracts', 'sampling_value_contracts', 'source_interface_self_view_contracts')
}
COHORTS['native-late-empty-header-rng-preservation'] = {
    name: COHORTS['native-late-empty-header-preservation'][name]
    for name in ('sampling_value_contracts', 'source_interface_self_view_contracts')
}
UNIT_CONTRACTS = {
    'native-late-empty-header': [
        'flattened_state_base::late_empty_header_tests::late_empty_header_requires_solved_nullable_slot_and_replays_exact_chain',
        'flattened_state_base::late_empty_header_tests::late_empty_header_does_not_admit_callbacks_or_initialized_or_shadowed_fields',
        'signature::late_empty_child_physical_slot_tests::late_empty_header_rejects_child_only_slot_change_with_declaring_slot_unchanged',
        'source_callbacks::late_empty_derived_producer_tests::late_empty_derived_producer_requires_real_published_body_context_and_same_header_endpoint',
        'representation_lowering::type_emission_tests::abstract_payload_reference_role_replays_original_modifier_and_exact_owner',
        'coercion::tests::erased_object_clone_recovery_records_recovery_shape',
    ],
}


def require_no_symlink_chain(path):
    for candidate in (path, *path.parents):
        if candidate.is_symlink():
            raise RuntimeError('source template symlink: ' + str(candidate))

def read_source_template(checkpoint):
    checkpoint = checkpoint.absolute()
    require_no_symlink_chain(checkpoint)
    checkpoint = checkpoint.resolve()
    paths = {name: checkpoint / name for name in ('RESULT.json', 'SOURCE-ROWS.json')}
    for path in paths.values():
        require_no_symlink_chain(path)
    provenance = {str(path): sha(path) for path in paths.values()}
    result = json.loads(paths['RESULT.json'].read_text())
    manifest = json.loads(paths['SOURCE-ROWS.json'].read_text())
    source = checkpoint / 'source'
    status = result.get('status')
    if (not isinstance(status, str) or not (status in ('PASS', 'FAIL') or status.startswith(('PASS_', 'FAIL_')))
            or result.get('final_guards_equal') is not True
            or result.get('all_started_children_reaped') is not True):
        raise RuntimeError('source template needs terminal PASS/FAIL and equal guards/reaped children')
    if result.get('source') != str(source):
        raise RuntimeError('source template RESULT source differs from its exact checkpoint/source path')
    require_no_symlink_chain(source)
    check_frozen_tree(source, manifest)
    for path, digest in provenance.items():
        if sha(path) != digest:
            raise RuntimeError('source template provenance changed: ' + path)
    return dict(checkpoint=checkpoint, source=source, manifest=manifest, provenance=provenance)

def source_template_plan(template, work):
    paths = source_paths(ROOT)
    manifest = relative_rows(ROOT, paths)
    destination_parent = work.parent
    while not destination_parent.exists():
        destination_parent = destination_parent.parent
    destination_device = destination_parent.stat().st_dev
    linked = set()
    copied_bytes = 0
    for relative in paths:
        current = ROOT / relative
        require_no_symlink_chain(current)
        original = template['source'] / relative
        if template['manifest'].get(relative) == manifest[relative]:
            if os.path.samefile(original, current):
                raise RuntimeError('source template links to live root input: ' + relative)
            if (original.stat().st_dev == destination_device
                    and original.stat().st_mode & 0o7777 == current.stat().st_mode & 0o7777):
                linked.add(relative)
                continue
        copied_bytes += current.stat().st_size
    return manifest, linked, copied_bytes

def guard_source_template(template, linked):
    require_no_symlink_chain(template['source'])
    for path, digest in template['provenance'].items():
        require_no_symlink_chain(Path(path))
        if sha(path) != digest:
            raise RuntimeError('source template provenance changed: ' + path)
    check_frozen_tree(template['source'], template['manifest'])
    for relative in linked:
        current = ROOT / relative
        require_no_symlink_chain(current)
        if os.path.samefile(template['source'] / relative, current):
            raise RuntimeError('source template links to live root input: ' + relative)

def freeze_from_source_template(template, source, manifest, linked, copied_bytes):
    guard_source_template(template, linked)
    if relative_rows(ROOT, source_paths(ROOT)) != manifest:
        raise RuntimeError('root source changed before template freeze')
    source.mkdir()
    for relative in manifest:
        destination = source / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        if relative in linked:
            # Link failure is explicit: silently copying a whole tree here could
            # exceed the preflight budget for the selected delta-only freeze.
            os.link(template['source'] / relative, destination)
        else:
            shutil.copy2(ROOT / relative, destination)
    check_frozen_tree(source, manifest)
    if relative_rows(ROOT, source_paths(ROOT)) != manifest:
        raise RuntimeError('root source changed during template freeze')
    guard_source_template(template, linked)
    return dict(checkpoint=str(template['checkpoint']), source=str(template['source']),
        provenance=dict(template['provenance']), linked_files=len(linked), copied_bytes=copied_bytes,
        result_sha256=template['provenance'][str(template['checkpoint'] / 'RESULT.json')],
        manifest_sha256=template['provenance'][str(template['checkpoint'] / 'SOURCE-ROWS.json')],
        method='hardlink-identical-immutable-template-files-copy-current-deltas', producer_reused=False)

def normal_syntax_dependency(build_log, dependency_dir, name):
    # A preceding compiler-unit build may leave another optimization profile in
    # deps. Only the authenticated normal Cargo invocation selects this input.
    records = [r for r in cargo_records(build_log)
        if r['target']['name'] == name and r['target']['kind'] == ['lib']
        and r['profile']['test'] is False and r['profile']['opt_level'] == '1']
    if len(records) != 1:
        raise RuntimeError('missing/ambiguous normal syntax dependency artifact: ' + name)
    paths = [Path(p) for p in records[0]['filenames'] if p.endswith('.rlib')]
    if len(paths) != 1 or paths[0].parent != dependency_dir or not paths[0].is_file() or paths[0].is_symlink():
        raise RuntimeError('normal syntax dependency has an invalid artifact path: ' + name)
    return paths[0]

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--build-root', type=Path, required=True)
    parser.add_argument('--cohort', choices=COHORTS, required=True)
    parser.add_argument('--reuse-producer', type=Path, help='Authenticated normal pair; only reviewed test/recipe changes permitted')
    parser.add_argument('--check-only', action='store_true', help='Frozen cargo check only; produces no authenticated translator or runtime acceptance')
    parser.add_argument('--source-template', type=Path, help='Guarded terminal checkpoint; link identical frozen sources independently of producer selection')
    args = parser.parse_args()
    if args.check_only and args.reuse_producer:
        parser.error('--check-only cannot reuse an executable producer')
    work = args.out.resolve(); build = args.build_root.resolve()
    if work.exists() or build.exists() or work == build or work.is_relative_to(build) or build.is_relative_to(work):
        parser.error('evidence and build directories must be distinct and fresh')
    template = read_source_template(args.source_template) if args.source_template else None
    template_manifest, template_linked, template_copied_bytes = source_template_plan(template, work) if template else (None, set(), 0)
    reserve = 2 * 1024**3
    source_budget = template_copied_bytes + 20 * 1024**2 if template else 180 * 1024**2
    build_budget_mib = 300 if args.check_only else (400 if args.reuse_producer else 1100)
    if not args.check_only and args.cohort in UNIT_CONTRACTS:
        build_budget_mib += 600
    if shutil.disk_usage(ROOT).free < reserve + source_budget or shutil.disk_usage(build.parent).free < reserve + build_budget_mib * 1024**2:
        parser.error('insufficient space for frozen sources and one normal compilation with 2GiB reserve')
    work.mkdir(parents=True); build.mkdir(parents=True)
    for name in ('hosts', 'tmp'): (build / name).mkdir()
    source = work / 'source'
    if template:
        manifest = template_manifest
        template_receipt = freeze_from_source_template(template, source, manifest, template_linked, template_copied_bytes)
    else:
        manifest = freeze(ROOT, source)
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
    if args.check_only:
        env['CARGO_PROFILE_DEV_OPT_LEVEL'] = '0'
    result = dict(status='RUNNING', whole_cli_accepted=False, cohort=args.cohort,
        source=str(source), build_root=str(build), tools=tools, environment=env,
        roles={}, hosts={}, commands=[])
    if template:
        result['source_template'] = template_receipt
    proof = None
    proof_source = source; proof_log = work/'build.stdout'; old_manifest = None
    provenance_inputs = dict(template['provenance']) if template else {}
    dependency_dir=build/'target/debug/deps'
    def save(): atomic_json(work/'RESULT.json', result)
    def guard():
        check_frozen_tree(source, manifest)
        if relative_rows(ROOT, source_paths(ROOT)) != manifest: raise RuntimeError('root source changed')
        if template: guard_source_template(template, template_linked)
        for path,digest in tools.items():
            if sha(path) != digest: raise RuntimeError('tool changed: '+path)
        for row in [*result['roles'].values(), *result['hosts'].values(), *result.get('standalone_dependencies', {}).values()]:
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
    if args.check_only:
        result['scope'] = 'Frozen metadata-only compiler preflight; no executable producer or native acceptance'
        try:
            run('check', [str(tc/'cargo'), 'check', '--offline', '--locked', '--lib', '--message-format=json'], 300)
            result['status'] = 'PASS_CHECK_ONLY'
        except BaseException as error:
            result.update(status='FAIL_PRESERVED', error=repr(error))
        finally:
            try:
                guard(); result['final_guards_equal'] = True
            except BaseException as error:
                result.update(status='FAIL_PRESERVED', final_guard_error=repr(error))
            result['all_started_children_reaped'] = all(c['outcome']['direct_child_reaped'] for c in result['commands'])
            save()
        print(json.dumps({k:result.get(k) for k in ('status','error','final_guards_equal','all_started_children_reaped')}, indent=2))
        return 0 if result['status'] == 'PASS_CHECK_ONLY' else 1
    try:
        if args.cohort in UNIT_CONTRACTS:
            if args.reuse_producer:
                raise RuntimeError('compiler unit cohort requires a fresh producer build')
            entry = run('compiler-late-empty-units', [str(tc/'cargo'), 'test', '--offline', '--locked',
                '--config', 'profile.test.opt-level=0', '--config', 'profile.test.debug=0',
                '--lib', '--', '--exact', *UNIT_CONTRACTS[args.cohort], '--nocapture', '--test-threads=1'])
            entry['verdict'] = verdict((work/'compiler-late-empty-units.stdout').read_text(), UNIT_CONTRACTS[args.cohort])
            save()
            if not entry['verdict']['exact_nonzero_pass']:
                raise RuntimeError('compiler late-empty unit contract census/verdict failed')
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
                'scripts/verify-native-translator-contracts.py',
                'scripts/test_checkpoint_verifier.py',  # reviewed dependency-selector regression contracts only
                'scripts/translate-focused-package.sh','tests/native_url_production_contracts.rs',
                'tests/native_reflection_production_contracts.rs',
                'tests/numbers_contracts.rs',  # reviewed native entry-name / Result exception assertions only
                'tests/source_static_imports.rs',  # reviewed UTF-16 caller expected-value type only
                'tests/csv_erased_storage_contracts.rs',  # reviewed synchronized-header caller projections only
                'docs/commons-cli-native-scope-correction.txt',  # policy documentation; no compiled input
                'tests/fixtures/native_url/NativeUrlProductionProbe.java'}
            delta={rel for rel in set(old_manifest)|set(manifest) if old_manifest.get(rel)!=manifest.get(rel)}
            if not delta<=allowed:raise RuntimeError('producer reuse has unreviewed source changes: '+str(sorted(delta)))
            result['roles']=json.loads((old/'ROLES.json').read_text())
            for name in ['RESULT.json','SOURCE-ROWS.json','ROLES.json','DEP-INFO-PROOF.json','build.stdout']:
                path=old/name;provenance_inputs[str(path)]=sha(path)
            library=Path(result['roles']['regular-rlib']['path'])
            dependency_dir=library.parent if library.parent.name=='deps' else library.parent/'deps'
            result['producer_reuse']=dict(checkpoint=str(old),source=str(proof_source),reviewed_delta=sorted(delta),provenance=provenance_inputs)
            if template:
                # Source byte sharing grants no producer authority. The same
                # dependency replay and reviewed-delta gates above still prove
                # reuse; record the two independent choices without ambiguity.
                result['source_template']['producer_reused'] = True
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
        env.update(JAVA2RUST_TEST_REGULAR_RLIB=result['roles']['regular-rlib']['path'],
            JAVA2RUST_TEST_DEPENDENCY_DIR=str(dependency_dir))
        result['environment']=env
        result['standalone_dependencies'] = {}
        for dependency in ('tree_sitter', 'tree_sitter_rust'):
            path = normal_syntax_dependency(proof_log, dependency_dir, dependency)
            result['standalone_dependencies'][dependency] = dict(path=str(path), sha256=sha(path))
        save()
        for name, selection in COHORTS[args.cohort].items():
            host=build/'hosts'/name
            command=[str(tc/'rustc'),'--edition=2024','--test',str(source/'tests'/(name+'.rs')),
                '--crate-name',name,'--extern','new_java2rust='+result['roles']['regular-rlib']['path'],
                '-L','dependency='+str(dependency_dir),'-C','debuginfo=0','-C','debug-assertions=on',
                '-C','overflow-checks=on','-o',str(host)]
            for dependency in ('tree_sitter','tree_sitter_rust'):
                command+=['--extern',dependency+'='+result['standalone_dependencies'][dependency]['path']]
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
