"""Small checkpoint guards/receipts; no translation or corpus algorithms."""
import sys
sys.dont_write_bytecode=True
import hashlib,json,os,re,shutil,subprocess
from pathlib import Path

def sha_bytes(value): return hashlib.sha256(value).hexdigest()
def sha(path): return sha_bytes(Path(path).read_bytes())
def atomic_json(path,value):
    path=Path(path);temporary=path.with_suffix(path.suffix+'.new');temporary.write_text(json.dumps(value,indent=2)+'\n');temporary.replace(path)
def file_rows(paths): return {str(Path(p).absolute()):sha(p)for p in sorted(set(map(Path,paths)))}
def check_rows(rows,label):
    for p,h in rows.items():
        if not Path(p).is_file() or sha(p)!=h: raise RuntimeError(label+' drift: '+p)
GIT='git'
def git(root,*args): return subprocess.check_output([GIT,'-C',str(root),*args])
def validate_manifest(rows):
    if not isinstance(rows,dict) or not rows:raise RuntimeError('source manifest must be a nonempty object')
    for path,digest in rows.items():
        if not isinstance(path,str) or Path(path).is_absolute() or '..' in Path(path).parts or path in ('','.') or not isinstance(digest,str) or re.fullmatch('[0-9a-f]{64}',digest)is None:raise RuntimeError('invalid source manifest row')
    return rows
def frozen_tree_rows(root):
    """Exact clean input tree, including dotfiles; never follow symlink inputs."""
    rows={}
    for folder,dirs,files in os.walk(root,followlinks=False):
        for name in dirs+files:
            path=Path(folder)/name
            if path.is_symlink():raise RuntimeError('frozen source symlink: '+str(path))
        for name in files:
            path=Path(folder)/name
            if not path.is_file():raise RuntimeError('nonregular frozen input: '+str(path))
            rows[str(path.relative_to(root))]=sha(path)
    return dict(sorted(rows.items()))
def check_frozen_tree(root,rows):
    validate_manifest(rows)
    if frozen_tree_rows(root)!=rows:raise RuntimeError('frozen source census/content drift')
def rust_tool_resolution(name,proxy):
    """Return an explicit rustup selection query only for a verified proxy."""
    proxy=Path(proxy)
    choices=[proxy.parent/'rustup',proxy.resolve()]
    for rustup in choices:
        if rustup.name=='rustup' and rustup.is_file() and os.path.samefile(proxy,rustup):
            return [str(rustup.resolve()),'which',name]
    return None
def selected_rust_tool(proxy,output):
    lines=output.splitlines()
    if len(lines)!=1 or not Path(lines[0]).is_absolute():raise RuntimeError('invalid rustup tool selection output')
    selected=Path(lines[0]).resolve()
    if not selected.is_file() or not os.access(selected,os.X_OK) or os.path.samefile(proxy,selected):raise RuntimeError('rustup did not select a real executable')
    return str(selected)

def source_paths(root):
    raw=git(root,'ls-files','-z').split(b'\0')+git(root,'ls-files','--others','--exclude-standard','-z','--','src','scripts','runtime','tests','.cargo','Cargo.toml','Cargo.lock','build.rs').split(b'\0')
    return sorted({os.fsdecode(p)for p in raw if p and not set(Path(os.fsdecode(p)).parts)&{'.git','.tmp','target','__pycache__'} and (root/os.fsdecode(p)).is_file()})
def relative_rows(root,paths): return {p:sha(root/p)for p in paths}
def freeze(root,destination):
    paths=source_paths(root);rows=relative_rows(root,paths)
    destination.mkdir()
    for p in paths:
        target=destination/p;target.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(root/p,target)
    if source_paths(root)!=paths or relative_rows(root,paths)!=rows or relative_rows(destination,paths)!=rows: raise RuntimeError('source changed during freeze')
    check_frozen_tree(destination,rows)
    return rows

def cargo_records(path):
    out=[]
    for line in Path(path).read_text().splitlines():
        try: value=json.loads(line)
        except ValueError: continue
        if value.get('reason')=='compiler-artifact':out.append(value)
    return out

def cargo_role(records,manifest,name,kind,test,expected_opt_level='0'):
    if expected_opt_level not in ('0','1'):raise RuntimeError('unsupported expected producer opt level')
    matches=[r for r in records if Path(r.get('manifest_path','')).resolve()==Path(manifest).resolve()and r.get('target',{}).get('name')==name and r['target'].get('kind')==kind and r.get('profile',{}).get('test')is test and r.get('executable')]
    if len(matches)!=1: raise RuntimeError(f'expected one Cargo role {name}/{kind}/{test}, got {len(matches)}')
    r=matches[0]
    if r['profile'].get('opt_level')!=expected_opt_level or r['profile'].get('debuginfo')!=0:raise RuntimeError('unexpected verified build profile')
    return r

def copy_artifact(source,destination,artifacts):
    source=Path(source);destination=Path(destination);destination.parent.mkdir(parents=True,exist_ok=True)
    if destination.exists():raise RuntimeError('artifact destination must be fresh')
    before=sha(source);shutil.copy2(source,destination)
    if sha(source)!=before or sha(destination)!=before:raise RuntimeError('artifact changed during copy')
    destination.chmod(0o555 if os.access(source,os.X_OK)else 0o444);artifacts[str(destination.resolve())]=before
    return str(destination.resolve())
def catalogue(text): return sorted(line[:-6]for line in text.splitlines()if line.endswith(': test'))
def select_tests(all_names,ignored,prefix,ignored_mode=False,expected_count=None,minimum_count=None):
    names=sorted(n for n in all_names if n.startswith(prefix)and((n in ignored)==ignored_mode))
    if not names:raise RuntimeError('empty selected test cohort: '+prefix)
    if expected_count is not None and len(names)!=expected_count:raise RuntimeError('test catalogue count differs: '+prefix)
    if minimum_count is not None and len(names)<minimum_count:raise RuntimeError('test catalogue shrank: '+prefix)
    return names

def observed_tests(text):
    before=text.split('\nfailures:\n',1)[0]
    observed=[]
    for name,status in re.findall(r'^test (.*?) \.\.\. (ok|FAILED|ignored)(?:[^\n]*)$',before,re.M):
        if name.endswith(' - should panic'):name=name[:-15]
        observed.append((name,status))
    return observed

def verdict(text,wanted):
    observed=observed_tests(text)
    summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',text)
    passed=bool(wanted)and len(observed)==len(wanted)and len(set(n for n,s in observed))==len(wanted)and{n for n,s in observed}==set(wanted)and all(s=='ok'for n,s in observed)and len(summaries)==1 and tuple(map(int,summaries[0]))==(len(wanted),0,0)
    return {'wanted':wanted,'observed':observed,'summary':summaries,'exact_nonzero_pass':passed}

def lifecycle_ok(outcome): return outcome.get('started')is True and outcome.get('exit_code')==0 and outcome.get('direct_child_reaped')is True and outcome.get('error')is None and outcome.get('pending_signal')is None and all(r.get('terminal_reaped')is True for r in outcome.get('cleanup',[]))
def terminal_status(commands,guard_ok,exception=None):
    return 'PASS_BOUNDED_CHECKPOINT'if commands and exception is None and guard_ok and all(lifecycle_ok(c.get('outcome',{}))and c.get('guards_equal')is True and c.get('verdict',{}).get('exact_nonzero_pass',True)for c in commands)else'FAIL_PRESERVED'

# This is an intentionally finite retry policy, not an arbitrary test-file waiver.
RETRY_TEST='src/jvm_cli_callback_tests.rs'
RETRY_RECIPES={
    'scripts/verify-jvm-callback-checkpoint.py',
    'scripts/checkpoint_support.py',
    'scripts/test_checkpoint_verifier.py',
}
RETRY_OLD_ASSERT='    assert_eq!(method_ids.len(), 33);\n'
RETRY_NEW_ASSERT='''    assert_eq!(method_ids.len(), expected_methods.len());
    for (index, id) in method_ids.iter().enumerate() {
        assert!(!method_ids[..index].contains(id), "duplicate original method declaration");
    }
'''

def reviewed_retry_delta(old_source,old_rows,source,rows):
    """Only the reviewed cardinality assertion fix and three recipe files."""
    validate_manifest(old_rows);validate_manifest(rows)
    if set(old_rows)!=set(rows):raise RuntimeError('reuse source census changed')
    changed={p for p in rows if old_rows[p]!=rows[p]}
    if RETRY_TEST not in changed or not changed <= RETRY_RECIPES|{RETRY_TEST}:
        raise RuntimeError('reuse requires the exact reviewed test-only delta')
    old=(Path(old_source)/RETRY_TEST).read_bytes()
    new=(Path(source)/RETRY_TEST).read_bytes()
    before=RETRY_OLD_ASSERT.encode();after=RETRY_NEW_ASSERT.encode()
    if old.count(before)!=1 or new!=old.replace(before,after,1):
        raise RuntimeError('reuse test delta exceeds the reviewed assertion correction')
    return {p:{'before':old_rows[p],'after':rows[p],
               'kind':'reviewed-test-assertion'if p==RETRY_TEST else'checker-recipe'}
            for p in sorted(changed)}

def unchanged_code_retry_delta(old_rows,rows):
    """Recipe-only retries must not change any producer, fixture or Cargo byte."""
    validate_manifest(old_rows);validate_manifest(rows)
    if set(old_rows)!=set(rows):raise RuntimeError('reuse source census changed')
    changed={p for p in rows if old_rows[p]!=rows[p]}
    if not changed<=RETRY_RECIPES:raise RuntimeError('unchanged-code reuse forbids non-recipe source changes')
    return {p:{'before':old_rows[p],'after':rows[p],'kind':'checker-recipe'}for p in sorted(changed)}

class CheckpointReuse:
    """Reauthenticated old prerequisites; never substitutes for fresh actual CLI.

    Legacy receipts did not digest logs. We reparse their guarded bytes, compare
    the recorded verdict, and pin the observed bytes for this entire new run.
    The result remains explicitly attributed to the old source and test host.
    """
    def __init__(self,path,source,rows,root,tools,env,specs,*,unchanged_code=False,producer_opt_level='0'):
        if producer_opt_level not in ('0','1') or (producer_opt_level!='0' and not unchanged_code):
            raise RuntimeError('unsupported reuse producer opt level/mode')
        self.unchanged_code=unchanged_code;self.producer_opt_level=producer_opt_level
        self.path=Path(path).resolve();self.work=self.path.parent
        self.file_rows={str(self.path):sha(self.path)}
        prior=json.loads(self.path.read_text());self.prior=prior
        if prior.get('status') not in {'PASS_BOUNDED_CHECKPOINT','FAIL_PRESERVED'}:
            raise RuntimeError('reuse requires a terminal checkpoint')
        if prior.get('final_guards_equal')is not True or prior.get('all_started_children_reaped')is not True or prior.get('error') or prior.get('final_guard_error'):
            raise RuntimeError('prior checkpoint guards/lifecycle/setup failed')
        if prior.get('scope',{}).get('complete_contract_suite')is not True or prior.get('scope',{}).get('actual_cli_requested')is not True:
            raise RuntimeError('reuse requires prior complete actual-CLI prerequisites')
        if {'gate':'runtime','reason':'explicitly skipped','accepted':False} not in prior.get('skipped',[]):
            raise RuntimeError('finite retry requires prior runtime explicitly skipped')
        self.old_source=Path(prior['source']['snapshot']).resolve()
        manifest=self.work/'SOURCE-ROWS.json';self.old_rows=validate_manifest(json.loads(manifest.read_text()))
        check_frozen_tree(self.old_source,self.old_rows)
        if prior['source'].get('rows')!=len(self.old_rows) or prior.get('bookends_after',{}).get('source_rows')!=self.old_rows:
            raise RuntimeError('prior source manifest/bookend mismatch')
        self.file_rows[str(manifest)]=sha(manifest)
        self.delta=(unchanged_code_retry_delta(self.old_rows,rows) if unchanged_code else reviewed_retry_delta(self.old_source,self.old_rows,source,rows))
        old_tools=prior['guards']['tools']
        if prior.get('bookends_after',{}).get('tools')!=old_tools:
            raise RuntimeError('prior tool bookends differ')
        # Recipe changes are authenticated against their archived old bytes;
        # every other tool/input must be the same actual current file/hash.
        recipe_paths={str((Path(root)/p).resolve()):p for p in RETRY_RECIPES}
        if not set(recipe_paths)<=set(old_tools) or not set(recipe_paths)<=set(tools):
            raise RuntimeError('missing explicit archived/current recipe role')
        for path,rel in recipe_paths.items():
            archived=self.old_source/rel
            if sha(archived)!=old_tools[path] or self.old_rows.get(rel)!=old_tools[path]:
                raise RuntimeError('archived prior recipe mismatch: '+rel)
            self.file_rows[str(archived)]=old_tools[path]
        old_external={p:h for p,h in old_tools.items()if p not in recipe_paths}
        current_external={p:h for p,h in tools.items()if p not in recipe_paths}
        if old_external!=current_external:raise RuntimeError('reuse external tool/input identities differ')
        check_rows(old_external,'prior external tool/input');self.file_rows.update(old_external)
        # Only output locations may vary. No silent JDK/profile/stack/feature or
        # environment changes are covered by the old execution receipts.
        output_keys={'CARGO_TARGET_DIR','TMPDIR','JAVA2RUST_JVM_CALLBACK_TARGET_DIR','JAVA2RUST_JVM_CLI_CALLBACK_TARGET_DIR'}
        old_env={k:v for k,v in prior['environment'].items()if k not in output_keys}
        new_env={k:v for k,v in env.items()if k not in output_keys}
        self.prior_opt_level='0'
        if unchanged_code:
            for prefix in ('DEV','TEST'):
                key='CARGO_PROFILE_'+prefix+'_OPT_LEVEL'
                if old_env.get(key)!='0' or new_env.get(key)!=producer_opt_level:
                    raise RuntimeError('reuse execution environment profile differs')
                old_env.pop(key);new_env.pop(key)
        if old_env!=new_env:raise RuntimeError('reuse execution environment differs')
        old_pin=prior.get('bookends_after',{}).get('pin_rows')
        pin_manifest=self.work/'PIN-ROWS.json'
        if old_pin is None or json.loads(pin_manifest.read_text())!=old_pin:
            raise RuntimeError('prior pin manifest/bookend mismatch')
        self.pin_rows=old_pin;self.file_rows[str(pin_manifest)]=sha(pin_manifest)
        self.roles=prior['roles'];artifacts=prior['artifacts']
        if set(artifacts)!=set(prior.get('bookends_after',{}).get('artifacts',{})) or artifacts!=prior['bookends_after']['artifacts']:
            raise RuntimeError('prior artifact bookends differ')
        check_rows(artifacts,'prior producer/host');self.file_rows.update(artifacts)
        if set(self.roles)!={'selected-toolchain','root-libtest','cli-libtest'}:
            raise RuntimeError('finite retry requires exact root/CLI host roles')
        for role in ['root-libtest','cli-libtest']:
            entry=self.roles[role]
            if artifacts.get(entry['path'])!=entry['sha256']:
                raise RuntimeError('prior host role/hash mismatch')
        self.commands={}
        for command in prior['commands']:
            label=command.get('label')
            if not isinstance(label,str)or re.fullmatch('[a-z0-9-]+',label)is None or label in self.commands:
                raise RuntimeError('invalid/duplicate prior command label')
            self.commands[label]=command
            for suffix in ['stdout','stderr']:
                p=self.work/(label+'.'+suffix);self.file_rows[str(p)]=sha(p)
            if command.get('guards_equal')is not True:
                raise RuntimeError('prior command guard failure: '+label)
            if label!='actual-cli-callbacks' and not lifecycle_ok(command.get('outcome',{})):
                raise RuntimeError('prior prerequisite command lifecycle failed: '+label)
        self.specs={s[0]:s for s in specs};self.validated={}
        if len(self.specs)!=len(specs):raise RuntimeError('duplicate reuse group specification')
        allowed={'select-cargo','select-rustc','select-rustdoc','root-build','root-list','root-ignored-list','cli-list','cli-ignored-list','actual-cli-callbacks'}|set(self.specs)
        if not set(self.commands)<=allowed or not allowed-{'select-cargo','select-rustc','select-rustdoc'}<=set(self.commands):
            raise RuntimeError('prior command/group coverage differs')
        self.catalogues={}
        for label,role in [('root','root-libtest'),('cli','cli-libtest')]:
            host=self.roles[role]['path']
            for suffix,args in [('list',['--list']),('ignored-list',['--list','--ignored'])]:
                c=self.commands[label+'-'+suffix]
                if c['command']!=[host,*args]:raise RuntimeError('prior catalogue host/arguments differ')
            names=catalogue((self.work/(label+'-list.stdout')).read_text())
            ignored=set(catalogue((self.work/(label+'-ignored-list.stdout')).read_text()))
            if not names or len(set(names))!=len(names)or not ignored<=set(names):raise RuntimeError('invalid prior catalogue')
            self.catalogues[role]=(names,ignored)
        build=self.work/'root-build.stdout'
        for role,name,kind in [('root-libtest','new_java2rust',['lib']),('cli-libtest','new-java2rust',['bin'])]:
            record=cargo_role(cargo_records(build),self.old_source/'Cargo.toml',name,kind,True)
            if record!=self.roles[role]['cargo_artifact']:raise RuntimeError('prior Cargo role epoch differs')
            if unchanged_code and any(record['profile'].get(key)is not True for key in ('debug_assertions','overflow_checks')):
                raise RuntimeError('prior artifact assertions/overflow checks are not enabled')
        for spec in specs:self._validate_group(spec)
        actual=self.commands['actual-cli-callbacks'];outcome=actual['outcome']
        prior_timeout=(unchanged_code and outcome.get('exit_code')==-15
            and outcome.get('error')==repr(subprocess.TimeoutExpired(actual['command'],1200))
            and 1200<=outcome.get('seconds',0)<1260
            and bool(outcome.get('cleanup')))
        if unchanged_code and not prior_timeout:
            raise RuntimeError('unchanged-code recovery requires the exact preparation timeout')
        if outcome.get('started')is not True or outcome.get('direct_child_reaped')is not True or (outcome.get('error')is not None and not prior_timeout) or outcome.get('pending_signal')is not None or not all(c.get('terminal_reaped')is True for c in outcome.get('cleanup',[])):
            raise RuntimeError('prior actual child did not finish cleanly')
        wanted=select_tests(*self.catalogues['root-libtest'],'jvm_cli_callback_tests::',True,1)
        expected=[self.roles['root-libtest']['path'],'--exact',*wanted,'--test-threads=1','--format','pretty','--color','never','--ignored']
        if unchanged_code:expected.append('--show-output')
        if actual['command']!=expected or actual.get('cwd')!=str(self.old_source)or actual.get('environment')!=prior['environment']:
            raise RuntimeError('prior actual host/recipe differs')
        actual_verdict=verdict((self.work/'actual-cli-callbacks.stdout').read_text(),wanted)
        if json.loads(json.dumps(actual_verdict))!=actual.get('verdict',{}):raise RuntimeError('prior actual verdict/log mismatch')
        if prior_timeout and (actual_verdict['observed'] or actual_verdict['summary'] or any(token in (self.work/('actual-cli-callbacks.'+suffix)).read_text().lower() for suffix in ('stdout','stderr') for token in ('panic','fatal runtime error','test result:','... failed'))):
            raise RuntimeError('prior timeout contains a behavioral verdict')
        if outcome.get('exit_code')not in (0,101)and not prior_timeout:raise RuntimeError('unexpected prior actual exit')
        self.prior_actual_timeout=prior_timeout
        if prior['status']=='PASS_BOUNDED_CHECKPOINT' and not actual_verdict['exact_nonzero_pass']:
            raise RuntimeError('prior passing status disagrees with actual log')
        self.guard()

    def _validate_group(self,spec):
        label,role,prefix,count,minimum=spec
        if label not in self.commands:raise RuntimeError('missing prior prerequisite: '+label)
        wanted=select_tests(*self.catalogues[role],prefix,False,count,minimum)
        c=self.commands[label];host=self.roles[role]['path']
        expected=[host,'--exact',*wanted,'--test-threads=1','--format','pretty','--color','never']
        if c['command']!=expected or c.get('cwd')!=str(self.old_source)or c.get('environment')!=self.prior['environment']:
            raise RuntimeError('prior cohort command/host/environment differs: '+label)
        computed=verdict((self.work/(label+'.stdout')).read_text(),wanted)
        if not computed['exact_nonzero_pass']or json.loads(json.dumps(computed))!=c.get('verdict',{}):
            raise RuntimeError('prior cohort verdict/log differs: '+label)
        self.validated[label]={'label':label,'source_snapshot':str(self.old_source),
            'source_manifest_sha256':self.file_rows[str(self.work/'SOURCE-ROWS.json')],
            'host_role':role,'host':host,'host_sha256':self.roles[role]['sha256'],
            'stdout_sha256':self.file_rows[str(self.work/(label+'.stdout'))],
            'stderr_sha256':self.file_rows[str(self.work/(label+'.stderr'))],
            'wanted':wanted,'verdict':computed,'prior_command':c}

    def cohort(self,label,names,ignored):
        self.guard()
        spec=self.specs[label];_,role,prefix,count,minimum=spec
        if (names,set(ignored))!=self.catalogues[role]:raise RuntimeError('fresh/prior test catalogues differ')
        if select_tests(names,ignored,prefix,False,count,minimum)!=self.validated[label]['wanted']:
            raise RuntimeError('fresh/prior prerequisite cohort differs')
        return self.validated[label]

    def guard(self):
        check_frozen_tree(self.old_source,self.old_rows)
        check_rows(self.file_rows,'reused evidence')

    def receipt(self):
        return {'policy':('unchanged-code-opt-profile-retry-v1' if self.unchanged_code else 'reviewed-method-count-assertion-retry-v1'),
                'prior_producer_opt_level':self.prior_opt_level,'current_producer_opt_level':self.producer_opt_level,
                'prior_actual_timeout':self.prior_actual_timeout,
                'prior_result':str(self.path),'prior_result_sha256':self.file_rows[str(self.path)],
                'source_delta':self.delta,'prior_source_snapshot':str(self.old_source),
                'attribution':'old prerequisite hosts/source; current actual CLI always executed fresh',
                'guarded_prior_files':dict(self.file_rows)}

def producer_source_view(checkpoint, result, roles, proof):
    """Resolve one-level recipe-only reuse without substituting verification sources.

    A passing consumer checkpoint is still required by the caller. The owning
    checkpoint may have failed later contracts, but must have a successful normal
    build and terminal guards. Its failures are never relabelled as passes.
    """
    checkpoint = Path(checkpoint).resolve()
    snapshot = checkpoint / 'source'
    snapshot_rows = json.loads((checkpoint / 'SOURCE-ROWS.json').read_text())
    check_frozen_tree(snapshot, snapshot_rows)
    source = snapshot
    rows = snapshot_rows
    receipts = {}
    reuse = result.get('producer_reuse')
    if reuse:
        owner = Path(reuse['checkpoint']).resolve()
        if owner == checkpoint:
            raise RuntimeError('cyclic producer reuse')
        required = {str(owner / name) for name in
                    ('RESULT.json', 'SOURCE-ROWS.json', 'ROLES.json', 'DEP-INFO-PROOF.json', 'build.stdout')}
        receipts = reuse['provenance']
        if set(receipts) != required:
            raise RuntimeError('incomplete producer reuse provenance')
        check_rows(receipts, 'producer reuse provenance')
        original = json.loads((owner / 'RESULT.json').read_text())
        if original.get('tools') != result.get('tools'):
            raise RuntimeError('producer owner/consumer toolchains differ')
        if original.get('producer_reuse'):
            raise RuntimeError('nested producer reuse is not supported')
        if original.get('source') != str(owner / 'source') or not original.get('status', '').startswith(('PASS_', 'FAIL')):
            raise RuntimeError('producer owner source/status is not terminal')
        if not (original.get('final_guards_equal') is True
                and original.get('all_started_children_reaped') is True
                and any(c['label'] == 'build' and lifecycle_ok(c['outcome'])
                        for c in original['commands'])):
            raise RuntimeError('producer owner lacks terminal successful normal build')
        if json.loads((owner / 'ROLES.json').read_text()) != roles or json.loads((owner / 'DEP-INFO-PROOF.json').read_text()) != proof:
            raise RuntimeError('reused producer roles/proof differ from owner')
        source = owner / 'source'
        if str(source) != reuse['source']:
            raise RuntimeError('reused producer source differs from owner')
        rows = json.loads((owner / 'SOURCE-ROWS.json').read_text())
        check_frozen_tree(source, rows)
        changed = sorted(p for p in rows.keys() | snapshot_rows.keys()
                         if rows.get(p) != snapshot_rows.get(p))
        # Exact reviewed harness-only corrections: public dependency access and
        # the historical runtime-asset census, respectively. Neither permits
        # changing compiled producer inputs; dependency replay below still
        # checks both snapshots independently.
        reviewed_test_recipes = {
            'tests/native_charset_deferred_conversion_contracts.rs',
            'tests/string_charset_contracts.rs',
            'tests/native_reflection_production_contracts.rs',  # exact shared-runtime libtest census
        }
        if changed != reuse['reviewed_delta'] or any(
                not p.startswith(('scripts/', 'docs/')) and p not in reviewed_test_recipes
                for p in changed):
            raise RuntimeError('producer reuse exceeds reviewed recipe-only delta')
    if Path(proof['source_root']).resolve() != source:
        raise RuntimeError('normal proof source root differs from producer owner')
    compiled = {}
    for role in proof['roles'].values():
        for raw, digest in role['dependencies'].items():
            path = Path(raw)
            if path.is_relative_to(source):
                relative = str(path.relative_to(source))
                if rows.get(relative) != digest or snapshot_rows.get(relative) != digest:
                    raise RuntimeError('reused compiled input differs: ' + relative)
                compiled[relative] = digest
    if not compiled:
        raise RuntimeError('normal proof has no compiled source inputs')
    return dict(source=str(source), rows=rows, snapshot=str(snapshot),
                snapshot_rows=snapshot_rows, receipts=receipts,
                build_log=str(source.parent / 'build.stdout'))


def guard_producer_source_view(view):
    check_frozen_tree(Path(view['source']), view['rows'])
    if view['source'] != view['snapshot']:
        check_frozen_tree(Path(view['snapshot']), view['snapshot_rows'])
    check_rows(view['receipts'], 'producer reuse provenance')
