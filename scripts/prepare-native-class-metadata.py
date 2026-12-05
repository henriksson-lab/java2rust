#!/usr/bin/env python3
"""Original-only finite JDK metadata preparation. Never native acceptance."""
import argparse,hashlib,json,os,pathlib,re,shutil,sys
sys.dont_write_bytecode=True
ROOT=pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/'scripts'))
from checkpoint_process import run_child
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--out',type=pathlib.Path,required=True)
parser.add_argument('--jdk-home',type=pathlib.Path,required=True)
parser.add_argument('--producer-checkpoint',type=pathlib.Path,required=True,help='Guard the recorded normal producer and use its frozen source census')
args=parser.parse_args()
WORK=args.out.resolve()
assert not WORK.exists(), 'Preparation output must be fresh'
WORK.mkdir(parents=True)
JDK=args.jdk_home.resolve()
CP=args.producer_checkpoint.resolve()
SNAPSHOT=CP/'source'
shutil.copyfile(ROOT/'scripts/NativeMetadataOracle.java',WORK/'NativeMetadataOracle.java')
sha=lambda p: hashlib.sha256(pathlib.Path(p).read_bytes()).hexdigest()
assert 'JAVA_VERSION="19.0.2"' in (JDK/'release').read_text()
registry=SNAPSHOT/'runtime/java-charset/data/registry.tsv'
stdlib=SNAPSHOT/'src/stdlib.rs'
raw=stdlib.read_text().split('jdk_exception_catalog! {',1)[1].split('\npub(crate) fn jdk_exception_binary_name',1)[0]
selected=set(re.findall(r'^\s*\w+\s*=>\s*\("([^"]+)",\s*\w+\),',raw,re.M))
selected.update(re.findall(r'^\s*\w+\s*=>\s*"([^"]+)",',raw,re.M))
selected.update(re.findall(r'^\s*"([^"]+)"\s*=>\s*"[^"]+",',raw,re.M))
assert 'java.lang.IllegalArgumentException' in selected and len(selected)>50
throwables=WORK/'native-throwable-catalogue.txt'
assert not throwables.exists(), 'Preparation output must be fresh'
throwables.write_text('\n'.join(sorted(selected))+'\n')
manifest=json.loads((CP/'SOURCE-ROWS.json').read_text())
assert sha(registry)==manifest[str(registry.relative_to(SNAPSHOT))]
assert sha(stdlib)==manifest[str(stdlib.relative_to(SNAPSHOT))]
roles=json.loads((CP/'ROLES.json').read_text())
guarded=[pathlib.Path(__file__).resolve(),ROOT/'scripts/NativeMetadataOracle.java',WORK/'NativeMetadataOracle.java',registry,stdlib,throwables,
    CP/'SOURCE-ROWS.json',CP/'ROLES.json',ROOT/'scripts/checkpoint_process.py',
    JDK/'bin/java',JDK/'bin/javac',JDK/'release',JDK/'lib/modules',JDK/'lib/libjava.so',JDK/'lib/server/libjvm.so']
guarded.extend(pathlib.Path(row['path']) for row in roles.values())
before={str(p):sha(p) for p in guarded}
assert all(before[row['path']]==row['sha256'] for row in roles.values())
expected=set(line.split('\t')[0] for line in registry.read_text().splitlines() if not line.startswith('#'))
assert len(expected)==173
commands=[]
compiled_oracle=None
def guard():
    assert before=={str(p):sha(p) for p in guarded}, 'original preparation input/tool/source drift'
    if compiled_oracle is not None:
        assert compiled_oracle=={str(p):sha(p) for p in (WORK/'classes').rglob('*.class')}, 'compiled oracle census/content drift'
def run(label,argv):
    guard()
    env={k:v for k,v in os.environ.items() if k not in ('JAVA_TOOL_OPTIONS','JDK_JAVA_OPTIONS','JDK_JAVAC_OPTIONS','_JAVA_OPTIONS','CLASSPATH','LD_PRELOAD','LD_AUDIT')}
    env.update(PATH='/usr/bin:/bin',JAVA_HOME=str(JDK),LANG='C.UTF-8',LC_ALL='C.UTF-8')
    outcome=run_child(argv,WORK,env,WORK/(label+'.stdout'),WORK/(label+'.stderr'),120)
    commands.append({'label':label,'argv':argv,'outcome':outcome})
    guard()
    assert outcome['exit_code']==0 and outcome['direct_child_reaped'] and not outcome['error'], outcome
    assert not (WORK/(label+'.stderr')).read_bytes(), 'unexpected original stderr'
(WORK/'classes').mkdir()
run('javac',[str(JDK/'bin/javac'),'-d',str(WORK/'classes'),str(WORK/'NativeMetadataOracle.java')])
compiled_oracle={str(p):sha(p) for p in (WORK/'classes').rglob('*.class')}
assert compiled_oracle
for attempt in (1,2):
    run('original-'+str(attempt),[str(JDK/'bin/java'),'-cp',str(WORK/'classes'),'NativeMetadataOracle',str(registry),str(throwables)])
assert (WORK/'original-1.stdout').read_bytes()==(WORK/'original-2.stdout').read_bytes()
rows=[line.split('\t') for line in (WORK/'original-1.stdout').read_text().splitlines()]
profiles={r[1]:{'class':r[2],'module':r[3],'loader':r[4],'loader_class':r[5],'parents':r[6].split(',') if r[6] else []} for r in rows if r[0]=='CHARSET'}
assert set(profiles)==expected
class_rows={r[1]:{'interface':r[2]=='true','module':r[3],'loader':r[4],'loader_class':r[5],'superclass':r[6],'interfaces':r[7].split(',') if r[7] else [],'class_byte_sha256':r[8],'class_byte_count':int(r[9])} for r in rows if r[0]=='CLASS'}
other={kind:[{'selected':r[1],'class':r[2],'module':r[3],'loader':r[4],'loader_class':r[5],'parents':r[6].split(',') if r[6] else []} for r in rows if r[0]==kind] for kind in ('DATE','THROWABLE','CONTROL')}
assert len(other['THROWABLE'])==len(selected)-1 and len(other['CONTROL'])==1
compiled=compiled_oracle
guard()
result={'scope':'ORIGINAL_ONLY_FINITE_JDK_METADATA_NOT_NATIVE_PARITY_OR_EXECUTABLE_LOADING','jdk':'19.0.2','canonical_charset_count':len(profiles),'throwable_count':len(other['THROWABLE']),'observed_class_count':len(class_rows),'profiles':profiles,'classes':class_rows,**other,'commands':commands,'guarded_inputs_sha256':before,'compiled_oracle_sha256':compiled,'repeat_outputs_equal':True,'output_sha256':sha(WORK/'original-1.stdout'),'final_guards_equal':True,'all_started_children_reaped':all(c['outcome']['direct_child_reaped'] for c in commands),'limitations':'Original-only canonical profile/class metadata observations; no native loading/initialization/constructor/invocation authority, no owned javac profile widening. Native Throwable catalogue census includes Object as a separate control; current facts/backend selection must be replayed before admitting any native origin row.'}
(WORK/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps({k:result[k] for k in ('scope','canonical_charset_count','throwable_count','observed_class_count','repeat_outputs_equal','final_guards_equal','all_started_children_reaped')}))
print('RESULT_SHA256',sha(WORK/'RESULT.json'))
headers=['#schema=java-native-original-classes-v1','#jdk_version=19.0.2',
    '#preparation_result_sha256='+sha(WORK/'RESULT.json'),
    '#oracle_source_sha256='+sha(WORK/'NativeMetadataOracle.java'),
    '#oracle_class_sha256='+next(iter(compiled.values())),
    '#registry_sha256='+sha(registry),'#native_catalogue_source_sha256='+sha(stdlib),
    '#jdk_modules_sha256='+sha(JDK/'lib/modules')]
metadata=[]
for canonical,row in sorted(profiles.items()):
    metadata.append('\t'.join(['CHARSET',canonical,row['class'],row['module'],row['loader'],','.join(row['parents'])]))
for kind in ('THROWABLE','DATE'):
    for row in other[kind]:
        metadata.append('\t'.join([kind,row['selected'],row['class'],row['module'],row['loader'],','.join(row['parents'])]))
for name,row in sorted(class_rows.items()):
    metadata.append('\t'.join(['CLASS',name,row['module'],row['loader'],row['loader_class'],row['superclass'],','.join(row['interfaces']),str(row['interface']).lower(),row['class_byte_sha256'],str(row['class_byte_count'])]))
(WORK/'original-classes.tsv').write_text('\n'.join(headers+metadata)+'\n')
guard()
print('METADATA_SHA256',sha(WORK/'original-classes.tsv'))
