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

def cargo_role(records,manifest,name,kind,test):
    matches=[r for r in records if Path(r.get('manifest_path','')).resolve()==Path(manifest).resolve()and r.get('target',{}).get('name')==name and r['target'].get('kind')==kind and r.get('profile',{}).get('test')is test and r.get('executable')]
    if len(matches)!=1: raise RuntimeError(f'expected one Cargo role {name}/{kind}/{test}, got {len(matches)}')
    r=matches[0]
    if r['profile'].get('opt_level')!='0' or r['profile'].get('debuginfo')!=0:raise RuntimeError('unexpected verified build profile')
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
