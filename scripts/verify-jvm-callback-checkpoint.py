#!/usr/bin/env python3
"""Frozen selected-callback checkpoint; never whole Commons CLI acceptance."""
import sys
sys.dont_write_bytecode=True
import argparse,json,os,shutil,signal,traceback
from pathlib import Path
import checkpoint_support as support
from checkpoint_process import run_child

CORE=[('constructor-actions','jvm_constructor_actions::tests::'),('origin','call_origin_contract_tests::'),('selection','original_java_authority::executable_selection::tests::'),('type','original_java_authority::executable_types::tests::'),('adaptation','original_java_authority::executable_adaptation::tests::'),('metadata','jvm_class_metadata::tests::'),('operation','jvm_operation_plan::tests::'),('assignment','jvm_assignment_boundary::tests::'),('reference','conversion_plan::jvm_reference_slot_conversion_contracts::'),('primitive-composition','lower::jvm_world_ops::tests::'),('lower','lower::jvm_world_contracts::'),('liveness','liveness::tests::'),('world','execution_world::tests::'),('callback-selection','jvm_callback_selection::tests::')]
CORE += [('callback-callers','jvm_callback_emit::tests::'),('callback-audit','jvm_callback_audit_tests::'),('audit-ir','lower::jvm_component_emission::audit_contracts::')]
CORE_MINIMUM=dict(zip([label for label,prefix in CORE],[16,4,2,2,2,10,12,4,6,2,11,19,6,2,1,2,3]))
FIELD_CORE=[('owned-parser-preparation','original_java_authority::raw_parser_policy_context_contracts::'),('value-origin-policy','parser::value_origin_policy_contracts::'),('raw-origin-policy','original_string_type_binding::raw_parser_policy_contracts::'),('field-authority','original_java_authority::field_selection::tests::'),('field-plan','jvm_operation_plan::field_ops::tests::'),('field-namespace','jvm_operation_plan::selected_field_namespace_contracts::')]
CORE=FIELD_CORE+CORE
CORE_MINIMUM.update(dict(zip([label for label,prefix in FIELD_CORE],[1,5,1,2,1,3])))
CORE_MINIMUM['assignment']=6
CORE_MINIMUM['raw-origin-policy']=4
CORE_MINIMUM['world']=8
CORE_MINIMUM['lower']=13
CORE += [('class-initialization','class_initialization::tests::'),('class-initialization-plan','class_initialization::plan::tests::')]
CORE_MINIMUM.update({'class-initialization':2,'class-initialization-plan':11})
CORE[1:1]=[('conditional-authority','original_java_authority::conditional_selection::tests::'),('conditional-recipes','jvm_operation_plan::conditional_ops::tests::')]
CORE_MINIMUM.update({'conditional-authority':4,'conditional-recipes':1})
CORE_MINIMUM['value-origin-policy']=6
CORE += [('native-reference-joins','reference_aggregate_join::tests::'),('native-null-conditional-shape','expr_shape::tests::null_ternary_preserves_the_other_branchs_allocation_and_dispatch')]
CORE_MINIMUM.update({'native-reference-joins':7,'native-null-conditional-shape':1})
CORE[1:1]=[('primitive-conditional-types','primitive_conditional_type::tests::'),('primitive-conditional-resolver','resolve::primitive_conditional_argument_contracts::'),('parameterized-arguments','original_java_authority::executable_adaptation::parameterized_argument_contracts::')]
CORE_MINIMUM.update({'primitive-conditional-types':4,'primitive-conditional-resolver':1,'parameterized-arguments':1})
CORE[1:1]=[('public-interface','jvm_operation_plan::tests::owned_public_interface_calls_plan_and_lower_without_admitting_generic_result_casts_or_source_interfaces'),('public-interface-receipt','jvm_operation_plan::tests::public_interface_receipt_cannot_be_reused_for_another_target_or_dispatch_mode')]
CORE_MINIMUM.update({'public-interface':1,'public-interface-receipt':1})
CORE[1:1]=[('planning-queries','original_java_authority::planning_queries::tests::'),('planning-query-body','jvm_operation_plan::tests::scoped_original_queries_do_not_authorize_changed_raw_body')]
CORE_MINIMUM.update({'planning-queries':3,'planning-query-body':1})
RESULT_USE_CORE=[('result-use-authority','original_java_authority::result_use::tests::'),('cast-helper-metadata','jvm_class_metadata::cast_helper_contracts::'),('cast-helper-catalog','jvm_cast_helpers::tests::'),('cast-helper-scaffold','jvm_source_scaffold::cast_helper_scaffold_contracts::'),('result-use-binding','jvm_binding_emit::result_completion_tests::'),('result-use-lowering','lower::jvm_world_ops::result_completion_tests::'),('result-use-parity','jvm_result_use_component_tests::')]
CORE += RESULT_USE_CORE
CORE_MINIMUM.update(dict(zip([label for label,_ in RESULT_USE_CORE],[2,3,1,2,2,4,1])))
LITERAL_CLASS_CORE=[('literal-class-provenance','jvm_operation_plan::class_literal_provenance_contracts::'),('literal-class-plan','jvm_operation_plan::literal_class_contracts::'),('literal-class-binding','jvm_binding_emit::literal_class_binding_tests::'),('literal-class-parity','jvm_class_literal_component_tests::')]
CORE += LITERAL_CLASS_CORE
CORE_MINIMUM.update({'literal-class-provenance':1,'literal-class-plan':2,'literal-class-binding':2,'literal-class-parity':1})
TYPE_OPERATION_CORE=[('type-operation-authority','original_java_authority::type_operations::tests::'),('type-operation-plan','jvm_operation_plan::type_operation_ops::tests::'),('type-operation-binding','jvm_binding_emit::type_operation_tests::'),('type-operation-lowering','lower::jvm_world_ops::type_operation_tests::'),('type-operation-parity','jvm_type_operation_component_tests::')]
CORE += TYPE_OPERATION_CORE
CORE_MINIMUM.update(dict(zip([label for label,_ in TYPE_OPERATION_CORE],[2,2,1,3,1])))
CORE_MINIMUM['cast-helper-metadata']=6
CORE += [('batch-world-context','batch_world_context_contracts::'),('signature-world-boundary','signature::jvm_world_boundary_contracts::')]
CORE_MINIMUM.update({'batch-world-context':2,'signature-world-boundary':2})
ITERATION_CORE=[('iteration-authority','original_java_authority::iterations::tests::'),('iteration-syntax','jvm_operation_plan::iteration_ops::syntax_contracts::'),('field-array-component','jvm_operation_plan::field_array_component_tests::'),('iteration-parity','jvm_live_iteration_tests::')]
CORE[1:1]=ITERATION_CORE
CORE_MINIMUM.update(dict(zip([label for label,_ in ITERATION_CORE],[2,1,2,1])))
GENERIC_CORE=[('generic-invocation-authority','original_java_authority::executable_adaptation::generic_invocation_contracts::'),('generic-adaptation-parity','jvm_generic_adaptation_tests::')]
CORE[1:1]=GENERIC_CORE
CORE_MINIMUM.update({'generic-invocation-authority':2,'generic-adaptation-parity':1})
CORE[1:1]=[('statement-world-boundary','lower::jvm_statement_world_contracts::')]
CORE_MINIMUM['statement-world-boundary']=3
CORE[1:1]=[('constructor-argument-authority','original_java_authority::constructor_argument_adaptation::tests::'),('constructor-argument-selection','jvm_source_scaffold::prethis_scaffold_selection_contracts::'),('constructor-argument-plan','jvm_operation_plan::constructor_argument_ops::tests::'),('constructor-argument-parity','jvm_constructor_argument_tests::')]
CORE_MINIMUM.update({'constructor-argument-authority':2,'constructor-argument-selection':2,'constructor-argument-plan':2,'constructor-argument-parity':1})
CORE[1:1]=[('invocation-view-authority','original_java_authority::executable_adaptation::reifiable_reference_view_contracts::'),('vararg-consumer-authority','original_java_authority::result_use::vararg_consumers::tests::'),('invocation-consumer-parity','jvm_invocation_consumer_tests::')]
CORE_MINIMUM.update({'invocation-view-authority':2,'vararg-consumer-authority':2,'invocation-consumer-parity':1})
CORE += [('native-negated-equality','lower::native_stream_consumer_contracts::negated_stream_equals_uses_original_dispatch_before_operator_shortcuts')]
CORE_MINIMUM['native-negated-equality']=1
CORE += [('component-bundle','jvm_component::bundle::tests::')]
CORE_MINIMUM['component-bundle']=4
CORE[1:1]=[
    ('catch-authority','original_java_authority::catch_selection::tests::'),
    ('catch-plan','jvm_operation_plan::catch_ops::tests::'),
    ('functional-authority','original_java_authority::functional_selection::tests::'),
    ('functional-factory','jvm_functional_helpers::tests::'),
    ('functional-body','jvm_operation_plan::functional_body_ops::contracts::'),
    ('functional-audit','jvm_callback_audit::functional_closure_contracts::'),
]
CORE_MINIMUM.update({'catch-authority':2,'catch-plan':3,'functional-authority':6,'functional-factory':2,'functional-body':2,'functional-audit':2})
CORE += [('callable-type-authority','original_java_authority::declared_callable_types::tests::'),
         ('boolean-consumer-plan','jvm_operation_plan::boolean_ops::tests::'),
         ('boolean-wrapper-field','jvm_operation_plan::field_ops::tests::boolean_wrapper_fact_requires_exact_bootstrap_declared_graph'),
         ('string-concat-plan','jvm_operation_plan::string_concat_ops::tests::')]
CORE_MINIMUM.update({'callable-type-authority':3,'boolean-consumer-plan':2,'boolean-wrapper-field':1,'string-concat-plan':1})
CORE_MINIMUM['audit-ir']=4
CORE += [('caller-sensitive-plan','jvm_operation_plan::tests::caller_sensitive_jdk_invocations_do_not_inherit_jni_execution_authority')]
CORE_MINIMUM['caller-sensitive-plan']=1
CORE += [('lambda-return-consumer','original_java_authority::result_use::lambda_return_consumers::tests::')]
CORE_MINIMUM['lambda-return-consumer']=1
CORE += [('source-member-scaffold','jvm_source_scaffold::source_member_scaffold_contracts::')]
CORE_MINIMUM['source-member-scaffold']=1
CORE += [('method-reference-authority','original_java_authority::functional_selection::method_references::tests::')]
CORE_MINIMUM['method-reference-authority']=1
CORE += [('reference-creation','jvm_reference_create_tests::')]
CORE_MINIMUM['reference-creation']=1


PIN_COMMIT='698b238276c0e22e97e4aec703a0b00201d29666'
PIN_SHA='9387a9189fe43bbacb538b0c626b7b1c68c09ec94ec0409dca3f138da5594fa1'

def tool(name):
    value=shutil.which(name)
    if not value: raise RuntimeError('missing tool: '+name)
    return str(Path(value).absolute()) # Preserve argv[0] for rustup proxy symlinks.
def arguments(argv=None):
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--root',type=Path,required=True)
    p.add_argument('--workspace',type=Path,required=True,help='Fresh evidence directory; artifacts never overwritten')
    p.add_argument('--jdk-home',type=Path,required=True)
    p.add_argument('--cargo-home',type=Path,default=Path(os.environ.get('CARGO_HOME',Path.home()/'.cargo')))
    p.add_argument('--build-target',type=Path)
    p.add_argument('--runtime-target',type=Path)
    p.add_argument('--source-snapshot',type=Path,help='Reuse immutable source with --source-manifest; no live-Main equality claim')
    p.add_argument('--source-manifest',type=Path)
    p.add_argument('--commons-cli-source',type=Path,help='Required for --actual-cli; exact untouched1.9.0 checkout')
    p.add_argument('--actual-cli',action='store_true')
    p.add_argument('--reuse-checkpoint',type=Path,help='Finite reviewed method-count retry: reuse authenticated old core/basic evidence, always run current actual CLI')
    p.add_argument('--reuse-unchanged-code',action='store_true',help='Recover an authenticated 1200s CLI preparation timeout with byte-identical compiled inputs; only checker recipes may differ, prior contracts retain their old producer attribution')
    p.add_argument('--producer-opt-level',choices=('0','1'),default='0',help='Translator test-host optimization; debug0, assertions and overflow checks required')
    p.add_argument('--skip-runtime',action='store_true')
    p.add_argument('--contract-cohort',action='append',choices=[label for label,_ in CORE],help='Run selected contracts plus mandatory owned-parser preparation and executable parity; omitted contracts are recorded as unverified')
    p.add_argument('--expected-runtime-docs',type=int,default=7)
    p.add_argument('--command-timeout',type=int,default=900)
    p.add_argument('--cli-timeout',type=int,default=1200)
    p.add_argument('--min-free-gib',type=float,default=2.0)
    p.add_argument('--extra-input',type=Path,action='append',default=[],help='Additional compilation input file outside git census')
    a=p.parse_args(argv)
    if bool(a.source_snapshot)!=bool(a.source_manifest):p.error('snapshot and manifest must be supplied together')
    if a.actual_cli and not a.commons_cli_source:p.error('--actual-cli requires --commons-cli-source')
    if a.actual_cli and a.contract_cohort:p.error('--actual-cli requires the complete contract suite')
    if a.reuse_checkpoint and (not a.actual_cli or not a.skip_runtime or a.contract_cohort):p.error('--reuse-checkpoint requires --actual-cli --skip-runtime and the complete prior contract suite')
    if a.reuse_unchanged_code and not a.reuse_checkpoint:p.error('--reuse-unchanged-code requires --reuse-checkpoint')
    if a.reuse_checkpoint and a.producer_opt_level!='0' and not a.reuse_unchanged_code:p.error('changing retry producer optimization requires --reuse-unchanged-code')
    if a.min_free_gib<0:p.error('free-space floor cannot be negative')
    if a.expected_runtime_docs<1 or a.command_timeout<1 or a.cli_timeout<1:p.error('counts/timeouts must be positive')
    return a

def producer_role(records,manifest,name,kind,opt_level):
    record=support.cargo_role(records,manifest,name,kind,True,expected_opt_level=opt_level)
    profile=record['profile']
    if profile.get('debug_assertions')is not True or profile.get('overflow_checks')is not True:
        raise RuntimeError('verified producer must retain assertions and overflow checks')
    return record

def contract_labels(requested):
    return set(requested)|{'owned-parser-preparation'} if requested else {label for label,_ in CORE}

def ordered_contracts(requested):
    if not requested:return list(CORE)
    prefixes=dict(CORE)
    labels=list(dict.fromkeys(['owned-parser-preparation',*requested]))
    return [(label,prefixes[label])for label in labels]

def main(argv=None):
    a=arguments(argv);root=a.root.resolve();work=a.workspace.resolve()
    if work==root or work.is_relative_to(root/'src') or work.is_relative_to(root/'runtime')or work.is_relative_to(root/'tests')or work.is_relative_to(root/'scripts'):raise SystemExit('evidence workspace cannot overlap source inputs')
    if a.commons_cli_source and work.is_relative_to(a.commons_cli_source.resolve()):raise SystemExit('workspace cannot overlap corpus pin')
    work.mkdir(parents=True,exist_ok=False)
    result={'status':'RUNNING','scope':{'kind':'selected JVM callback checkpoint','whole_cli_accepted':False,'whole_source_authority':False,'actual_cli_requested':a.actual_cli},'commands':[],'skipped':[],'artifacts':{},'roles':{},'environment':{},'guards':{}}
    save=lambda:support.atomic_json(work/'RESULT.json',result)
    commands=result['commands'];artifacts=result['artifacts'];exception=None;guard_ok=False;guard=None;reuse=None;group_passed={}
    def halt(sig,frame):raise KeyboardInterrupt('checkpoint signal '+str(sig))
    previous={sig:signal.signal(sig,halt) for sig in (signal.SIGINT,signal.SIGTERM)}
    try:
        cargo=tool('cargo');rustc=tool('rustc');rustdoc=tool('rustdoc');git=tool('git');cc=tool(os.environ.get('CC','cc'));ar=tool(os.environ.get('AR','ar'))
        support.GIT=git
        jdk=a.jdk_home.resolve();home=a.cargo_home.resolve()
        if 'JAVA_VERSION="19'not in(jdk/'release').read_text():raise RuntimeError('checkpoint requires JDK19')
        build=(a.build_target or work/'build-target').resolve();runtime=(a.runtime_target or work/'runtime-target').resolve()
        if build==runtime:raise RuntimeError('root/runtime targets must be separate')
        protected=[root/p for p in ['src','runtime','tests','scripts','.git']]
        if a.source_snapshot:protected.append(a.source_snapshot.resolve())
        if a.commons_cli_source:protected.append(a.commons_cli_source.resolve())
        for target in [build,runtime,work]:
            if any(target==p or target.is_relative_to(p) or p.is_relative_to(target) for p in protected):raise RuntimeError('output overlaps protected source/pin')
        if build.is_relative_to(runtime) or runtime.is_relative_to(build):raise RuntimeError('build targets overlap')
        if build.exists() or runtime.exists():raise RuntimeError('build/runtime targets must be fresh and exclusively owned')
        for folder in [build,runtime,work/'tmp',work/'producer']:folder.mkdir(parents=True,exist_ok=False)
        relevant={k:v for k,v in os.environ.items()if k in ['HOME','USER','LOGNAME','SYSTEMROOT','LD_LIBRARY_PATH','RUSTUP_HOME']}
        relevant.update(PATH=str(Path(cargo).parent)+':'+str(jdk/'bin')+':/usr/local/bin:/usr/bin:/bin',CARGO=cargo,RUSTC=rustc,RUSTDOC=rustdoc,CC=cc,AR=ar,CARGO_HOME=str(home),CARGO_TARGET_DIR=str(build),CARGO_NET_OFFLINE='true',CARGO_INCREMENTAL='0',CARGO_PROFILE_DEV_OPT_LEVEL=a.producer_opt_level,CARGO_PROFILE_DEV_DEBUG='0',CARGO_PROFILE_DEV_INCREMENTAL='false',CARGO_PROFILE_TEST_OPT_LEVEL=a.producer_opt_level,CARGO_PROFILE_TEST_DEBUG='0',CARGO_PROFILE_TEST_INCREMENTAL='false',RUST_MIN_STACK='8388608',TMPDIR=str(work/'tmp'),JAVA_HOME=str(jdk),JAVA2RUST_JVM_JDK=str(jdk),JAVA2RUST_JVM_CALLBACK_TARGET_DIR=str(work/'component-target'),JAVA2RUST_JVM_CLI_CALLBACK_TARGET_DIR=str(work/'cli-component-target'),JAVA2RUST_JVM_COMPONENT_PROFILE='1',PYTHONDONTWRITEBYTECODE='1',RUSTUP_AUTO_INSTALL='0',LANG='C.UTF-8',LC_ALL='C.UTF-8',TZ='UTC')
        env=relevant;result['environment']=dict(relevant)
        if a.commons_cli_source:env['JAVA2RUST_COMMONS_CLI_SOURCE']=str(a.commons_cli_source.resolve());result['environment']=dict(env)
        helper_dir=Path(__file__).resolve().parent
        tool_inputs=[cargo,rustc,rustdoc,git,cc,ar,jdk/'bin/java',jdk/'bin/javac',jdk/'lib/modules',jdk/'lib/server/libjvm.so',jdk/'release',jdk/'include/jni.h',jdk/'include/linux/jni_md.h',*helper_dir.glob('*.py'),*a.extra_input]
        tool_rows=support.file_rows(tool_inputs);result['guards']['tools']=tool_rows
        if a.source_snapshot:
            source=a.source_snapshot.resolve();manifest=a.source_manifest.resolve();rows=support.validate_manifest(json.loads(manifest.read_text()));tool_rows[str(manifest)]=support.sha(manifest);guard_live=False
        else:
            source=work/'source';rows=support.freeze(root,source);guard_live=True
        support.check_frozen_tree(source,rows)
        support.atomic_json(work/'SOURCE-ROWS.json',rows);result['source']={'snapshot':str(source),'rows':len(rows),'guard_live_main':guard_live};save()
        pin_rows=None;pin=None
        if a.commons_cli_source:
            pin=a.commons_cli_source.resolve()
            if support.git(pin,'rev-parse','HEAD').decode().strip()!=PIN_COMMIT or support.git(pin,'status','--porcelain'):raise RuntimeError('CLI pin commit/status mismatch')
            paths=[os.fsdecode(p)for p in support.git(pin,'ls-files','-z').split(b'\0')if p];pin_rows=support.relative_rows(pin,paths)
            if len(pin_rows)!=116 or support.sha_bytes(json.dumps(pin_rows,sort_keys=True,separators=(',',':')).encode())!=PIN_SHA:raise RuntimeError('CLI pin116 content mismatch')
            support.atomic_json(work/'PIN-ROWS.json',pin_rows)
        def guard():
            support.check_frozen_tree(source,rows)
            if guard_live and(support.source_paths(root)!=sorted(rows)or support.relative_rows(root,rows)!=rows):raise RuntimeError('live source drift')
            support.check_rows(tool_rows,'tool/input');support.check_rows(artifacts,'producer/host')
            if pin_rows is not None:
                if support.relative_rows(pin,pin_rows)!=pin_rows or support.git(pin,'rev-parse','HEAD').decode().strip()!=PIN_COMMIT or support.git(pin,'status','--porcelain'):raise RuntimeError('CLI pin drift')
            if reuse is not None:reuse.guard()
        def run(label,command,timeout=None,must_pass=True):
            guard();free=shutil.disk_usage(work).free
            free_volumes={str(p):shutil.disk_usage(p).free for p in [work,build,runtime]}
            if any(v<a.min_free_gib*2**30 for v in free_volumes.values()):raise RuntimeError('insufficient target/workspace volume free space before '+label)
            entry={'label':label,'command':list(map(str,command)),'cwd':str(source),'environment':dict(env),'workspace_free_before':free,'volume_free_before':free_volumes};commands.append(entry);save();print('START '+label,flush=True)
            entry['outcome']=run_child(entry['command'],source,env,work/(label+'.stdout'),work/(label+'.stderr'),timeout or a.command_timeout)
            try:guard();entry['guards_equal']=True
            except BaseException as e:entry['guards_equal']=False;entry['guard_error']=repr(e);save();raise
            save();print('END '+label+' '+str(entry['outcome']['exit_code']),flush=True)
            if must_pass and not support.lifecycle_ok(entry['outcome']):raise RuntimeError('command lifecycle failed: '+label)
            return entry
        def host_catalogue(label,host):
            run(label+'-list',[host,'--list']);run(label+'-ignored-list',[host,'--list','--ignored'])
            return support.catalogue((work/(label+'-list.stdout')).read_text()),set(support.catalogue((work/(label+'-ignored-list.stdout')).read_text()))
        def cohort(label,host,all_names,ignored,prefix,ignored_mode=False,count=None,timeout=None,minimum=None):
            if reuse is not None and label in reuse.specs:
                guard();entry=reuse.cohort(label,all_names,ignored)
                result['reused_groups'].append(entry);group_passed[label]=True
                save();print('REUSED '+label+' FROM '+entry['host'],flush=True);guard();return True
            wanted=support.select_tests(all_names,ignored,prefix,ignored_mode,count,minimum);args=[host,'--exact',*wanted,'--test-threads=1','--format','pretty','--color','never']
            if ignored_mode:args+=['--ignored']
            if label=='actual-cli-callbacks':args+=['--show-output']
            entry=run(label,args,timeout,must_pass=False);entry['verdict']=support.verdict((work/(label+'.stdout')).read_text(),wanted);group_passed[label]=support.lifecycle_ok(entry['outcome'])and entry['verdict']['exact_nonzero_pass'];save();return group_passed[label]
        # Resolve rustup proxies in the exact source cwd before executing Cargo.
        # Query commands themselves are lifecycle-owned and input-guarded.
        selected={}
        for name,proxy in [('cargo',cargo),('rustc',rustc),('rustdoc',rustdoc)]:
            query=support.rust_tool_resolution(name,proxy)
            if query:
                tool_rows.update(support.file_rows([query[0]]))
                run('select-'+name,query)
                actual=support.selected_rust_tool(proxy,(work/('select-'+name+'.stdout')).read_text())
            else:actual=str(Path(proxy).resolve())
            tool_rows.update(support.file_rows([actual]));selected[name]=actual
        cargo=selected['cargo'];rustc=selected['rustc'];rustdoc=selected['rustdoc']
        env.update(CARGO=cargo,RUSTC=rustc,RUSTDOC=rustdoc,PATH=str(Path(cargo).parent)+':'+env['PATH'])
        result['environment']=dict(env);result['roles']['selected-toolchain']=selected;save();guard()
        if a.reuse_checkpoint:
            specs=[('audit-cli-contracts','cli-libtest','jvm_audit_cli_contracts::',4,None),
                   *[(label,'root-libtest',prefix,None,CORE_MINIMUM[label])for label,prefix in CORE],
                   ('callback-parity','root-libtest','jvm_component_callback_tests::',1,None)]
            reuse=support.CheckpointReuse(a.reuse_checkpoint,source,rows,root,tool_rows,env,specs,unchanged_code=a.reuse_unchanged_code,producer_opt_level=a.producer_opt_level)
            if reuse.pin_rows!=pin_rows:raise RuntimeError('reuse/current CLI pin rows differ')
            result['reuse']=reuse.receipt();result['reused_groups']=[]
            result['scope'].update(verification_mode='fresh_actual_with_attributed_prior_prerequisites',
                current_host_complete_contract_suite=False,runtime_verified_in_this_checkpoint=False)
            save();guard()
        run('root-build',[cargo,'test','--offline','--locked','--lib','--bin','new-java2rust','--no-run','--message-format=json'])
        record=producer_role(support.cargo_records(work/'root-build.stdout'),source/'Cargo.toml','new_java2rust',['lib'],a.producer_opt_level)
        host=support.copy_artifact(record['executable'],work/'producer/root-libtest',artifacts);result['roles']['root-libtest']={'path':host,'sha256':artifacts[host],'cargo_artifact':record};save()
        names,ignored=host_catalogue('root',host)
        cli_record=producer_role(support.cargo_records(work/'root-build.stdout'),source/'Cargo.toml','new-java2rust',['bin'],a.producer_opt_level)
        cli_host=support.copy_artifact(cli_record['executable'],work/'producer/cli-libtest',artifacts);result['roles']['cli-libtest']={'path':cli_host,'sha256':artifacts[cli_host],'cargo_artifact':cli_record};save()
        cli_names,cli_ignored=host_catalogue('cli',cli_host)
        cohort('audit-cli-contracts',cli_host,cli_names,cli_ignored,'jvm_audit_cli_contracts::',count=4)
        cohort('component-cli-contracts',cli_host,cli_names,cli_ignored,'jvm_component_cli_contracts::',count=3)
        selected_contracts=contract_labels(a.contract_cohort)
        ordered=ordered_contracts(a.contract_cohort)
        result['scope']['contract_cohorts']=[label for label,_ in ordered]
        result['scope']['complete_contract_suite']=not bool(a.contract_cohort)
        for label,prefix in CORE:
            if label not in selected_contracts:
                result['skipped'].append({'gate':label,'reason':'focused contract selection','accepted':False});save()
        for label,prefix in ordered:
            passed=cohort(label,host,names,ignored,prefix,minimum=CORE_MINIMUM[label])
            if label in {'owned-parser-preparation','planning-queries','planning-query-body','public-interface','public-interface-receipt','primitive-conditional-types','primitive-conditional-resolver','parameterized-arguments','conditional-recipes','batch-world-context','signature-world-boundary','type-operation-authority','type-operation-plan','iteration-authority','iteration-syntax','field-array-component','generic-invocation-authority','statement-world-boundary','constructor-argument-plan','constructor-argument-authority','constructor-argument-selection','invocation-view-authority','vararg-consumer-authority'} and not passed:
                result['skipped'].append({'gate':'remaining-contracts-and-runtime','reason':label+' prerequisite failed','accepted':False});save()
                raise RuntimeError(label+' failed; repair shared pipeline before expensive component gates')
        basic=cohort('callback-parity',host,names,ignored,'jvm_component_callback_tests::',count=1)
        composition_ok=group_passed.get('primitive-composition',False)
        if a.actual_cli:
            if basic and composition_ok:cohort('actual-cli-callbacks',host,names,ignored,'jvm_cli_callback_tests::',True,1,a.cli_timeout)
            else:result['skipped'].append({'gate':'actual-cli-callbacks','reason':'basic executable/composition prerequisite failed','accepted':False});save()
        else:result['skipped'].append({'gate':'actual-cli-callbacks','reason':'not requested','accepted':False});save()
        if not a.skip_runtime:
            env.update(CARGO_PROFILE_DEV_OPT_LEVEL='0',CARGO_PROFILE_TEST_OPT_LEVEL='0')
            env['CARGO_TARGET_DIR']=str(runtime)
            manifest=source/'runtime/java-jvm/Cargo.toml';cmd=[cargo,'test','--offline','--locked','--manifest-path',str(manifest),'--no-run','--message-format=json']
            for name in ['authenticated_callbacks','callbacks','fields','platform','interfaces','caller_scope']:cmd+=['--test',name]
            run('runtime-build',cmd);records=support.cargo_records(work/'runtime-build.stdout')
            for name in ['authenticated_callbacks','callbacks','fields','platform','interfaces','caller_scope']:
                record=support.cargo_role(records,manifest,name,['test'],True);executable=support.copy_artifact(record['executable'],work/'producer'/name,artifacts);result['roles'][name]={'path':executable,'sha256':artifacts[executable],'cargo_artifact':record};save();all_names,ignored_names=host_catalogue(name,executable);cohort('runtime-'+name,executable,all_names,ignored_names,'')
            entry=run('runtime-docs',[cargo,'test','--offline','--locked','--manifest-path',str(manifest),'--doc'],must_pass=False)
            text=(work/'runtime-docs.stdout').read_text();observed=support.observed_tests(text);entry['verdict']=support.verdict(text,[n for n,s in observed]);entry['verdict']['exact_nonzero_pass']&=len(observed)==a.expected_runtime_docs;save()
        else:result['skipped'].append({'gate':'runtime','reason':'explicitly skipped','accepted':False});save()
        guard();guard_ok=True
    except BaseException as e:
        exception=repr(e);result['error']=exception;result['traceback']=traceback.format_exc()
    finally:
        if guard is not None:
            try:
                guard();guard_ok=True
                result['bookends_after']={'tools':support.file_rows(tool_rows),'artifacts':support.file_rows(artifacts),'source_rows':support.frozen_tree_rows(source),'pin_rows':support.relative_rows(pin,pin_rows) if pin_rows is not None else None}
            except BaseException as e:guard_ok=False;result['final_guard_error']=repr(e)
        result['final_guards_equal']=guard_ok;result['status']=support.terminal_status(commands,guard_ok,exception)
        if any(s['gate']=='actual-cli-callbacks'and s['reason']!='not requested'for s in result['skipped']):result['status']='FAIL_PRESERVED'
        result['all_started_children_reaped']=all(c.get('outcome',{}).get('direct_child_reaped')is True for c in commands if c.get('outcome',{}).get('started'))
        try:save()
        finally:
            for sig,handler in previous.items():signal.signal(sig,handler)
    print(json.dumps({'status':result['status'],'workspace':str(work),'scope':result['scope']}),flush=True)
    return 0 if result['status']=='PASS_BOUNDED_CHECKPOINT'else 1
if __name__=='__main__':raise SystemExit(main())
