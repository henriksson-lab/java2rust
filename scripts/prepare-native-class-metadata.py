#!/usr/bin/env python3
"""Original-only finite JDK metadata preparation. Never native acceptance."""
import argparse,hashlib,json,os,pathlib,re,shutil,sys
sys.dont_write_bytecode=True
ROOT=pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/'scripts'))
from checkpoint_process import run_child

def sha(path):
    return hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()


def extract_catalogue(source):
    """Read the closed macro grammar, preserving aliases and direct edges."""
    matches = re.findall(r'jdk_exception_catalog! \{(.*?)\n\}\n', source, re.S)
    assert len(matches) == 1, 'expected exactly one native exception catalogue'
    aliases, edges = {}, {}
    raw_edges = []
    for section in ('parents', 'names', 'qualified'):
        match = re.search(r'\b' + section + r'\s*\{(.*?)\}', matches[0], re.S)
        assert match, 'missing catalogue section: ' + section
        for line in match[1].splitlines():
            line = line.split('//', 1)[0].strip()
            if not line:
                continue
            if section == 'parents':
                row = re.fullmatch(r'(\w+)\s*=>\s*\("([^"\n]+)",\s*(\w+)\),', line)
                assert row, 'unrecognized catalogue parent row'
                alias, binary, parent = row.groups()
                raw_edges.append((binary, parent))
            elif section == 'names':
                row = re.fullmatch(r'(\w+)\s*=>\s*"([^"\n]+)",', line)
                assert row, 'unrecognized catalogue name row'
                alias, binary = row.groups()
            else:
                row = re.fullmatch(r'"([^"\n]+)"\s*=>\s*"([^"\n]+)",', line)
                assert row, 'unrecognized qualified catalogue row'
                binary, parent = row.groups()
                alias = binary
                raw_edges.append((binary, parent))
            assert alias not in aliases and binary not in aliases.values(), 'duplicate catalogue identity'
            aliases[alias] = binary
    for binary, parent in raw_edges:
        parent = aliases.get(parent, parent)
        assert parent in aliases.values(), 'unselected catalogue parent'
        assert binary not in edges, 'duplicate catalogue edge'
        edges[binary] = parent
    assert 'java.lang.IllegalArgumentException' in aliases.values() and len(aliases) > 50
    return {'aliases': aliases, 'edges': edges}


EXTENSION_PROFILES = {
    'invalid-mark': {
        'throwables': {'java.nio.InvalidMarkException': 'java.lang.IllegalStateException'},
        'classes': {'java.nio.InvalidMarkException': 'java.lang.IllegalStateException'},
    },
    'coder-values': {
        'throwables': {
            'java.nio.charset.CharacterCodingException': 'java.io.IOException',
            'java.nio.charset.MalformedInputException': 'java.nio.charset.CharacterCodingException',
            'java.nio.charset.UnmappableCharacterException': 'java.nio.charset.CharacterCodingException',
        },
        'classes': {
            'java.nio.charset.CharacterCodingException': 'java.io.IOException',
            'java.nio.charset.MalformedInputException': 'java.nio.charset.CharacterCodingException',
            'java.nio.charset.UnmappableCharacterException': 'java.nio.charset.CharacterCodingException',
            'java.nio.charset.CoderResult': 'java.lang.Object',
            'java.nio.charset.CodingErrorAction': 'java.lang.Object',
        },
    },
    'builtin-coders': {
        'throwables': {'java.nio.charset.CoderMalfunctionError': 'java.lang.Error'},
        'classes': {
            'java.nio.charset.CharsetDecoder': 'java.lang.Object',
            'java.nio.charset.CharsetEncoder': 'java.lang.Object',
            'java.nio.charset.CoderMalfunctionError': 'java.lang.Error',
            'sun.nio.cs.ISO_8859_1$Decoder': 'java.nio.charset.CharsetDecoder',
            'sun.nio.cs.ISO_8859_1$Encoder': 'java.nio.charset.CharsetEncoder',
            'sun.nio.cs.US_ASCII$Decoder': 'java.nio.charset.CharsetDecoder',
            'sun.nio.cs.US_ASCII$Encoder': 'java.nio.charset.CharsetEncoder',
            'sun.nio.cs.UTF_16$Decoder': 'sun.nio.cs.UnicodeDecoder',
            'sun.nio.cs.UTF_16$Encoder': 'sun.nio.cs.UnicodeEncoder',
            'sun.nio.cs.UTF_16BE$Decoder': 'sun.nio.cs.UnicodeDecoder',
            'sun.nio.cs.UTF_16BE$Encoder': 'sun.nio.cs.UnicodeEncoder',
            'sun.nio.cs.UTF_16LE$Decoder': 'sun.nio.cs.UnicodeDecoder',
            'sun.nio.cs.UTF_16LE$Encoder': 'sun.nio.cs.UnicodeEncoder',
            'sun.nio.cs.UTF_8$Decoder': 'java.nio.charset.CharsetDecoder',
            'sun.nio.cs.UTF_8$Encoder': 'java.nio.charset.CharsetEncoder',
            'sun.nio.cs.UnicodeDecoder': 'java.nio.charset.CharsetDecoder',
            'sun.nio.cs.UnicodeEncoder': 'java.nio.charset.CharsetEncoder',
        },
    },
}


def validate_catalogue_extension(base, candidate, profile='invalid-mark'):
    assert profile in EXTENSION_PROFILES, 'unknown extension profile'
    added = EXTENSION_PROFILES[profile]['throwables']
    assert not set(added) & set(base['aliases'].values()), 'extension already in base'
    assert candidate['aliases'] == dict(base['aliases'], **{name: name for name in added}), 'unexpected catalogue alias delta'
    assert candidate['edges'] == dict(base['edges'], **added), 'unexpected catalogue parent delta'


def checkpoint_roles(checkpoint):
    legacy, modern = checkpoint / 'ROLES.json', checkpoint / 'RESULT.json'
    evidence = []
    roles = None
    if modern.exists():
        result = json.loads(modern.read_text())
        assert result.get('status') == 'PASS_NATIVE_TRANSLATOR_CONTRACTS_NOT_CLI_ACCEPTANCE', 'not a terminal normal native checkpoint'
        assert pathlib.Path(result.get('source', '')).resolve() == (checkpoint / 'source').resolve(), 'checkpoint source snapshot mismatch'
        assert result.get('final_guards_equal') is True and result.get('all_started_children_reaped') is True, 'checkpoint guards/reaping not proved'
        roles = result['roles']
        evidence.append(modern)
    if legacy.exists():
        old = json.loads(legacy.read_text())
        assert roles is None or old == roles, 'legacy and modern checkpoint roles disagree'
        roles = old
        evidence.append(legacy)
    assert roles is not None and set(roles) == {'cli', 'regular-rlib'}, 'normal native role pair required'
    for role, row in roles.items():
        assert isinstance(row.get('path'), str) and re.fullmatch('[0-9a-f]{64}', row.get('sha256', '')), 'invalid producer role'
        artifact = row.get('cargo_artifact')
        if modern.exists():
            assert artifact and artifact.get('reason') == 'compiler-artifact' and artifact.get('profile', {}).get('test') is False, 'normal Cargo role required'
            assert row['path'] in artifact.get('filenames', []), 'role not in Cargo artifact'
            assert artifact['target']['kind'] == (['bin'] if role == 'cli' else ['lib']), 'wrong normal role kind'
    return roles, evidence


def metadata_rows(text):
    rows = [line for line in text.splitlines() if line and not line.startswith('#')]
    keys = [(row.split('\t')[0], row.split('\t')[1]) for row in rows]
    assert len(keys) == len(set(keys)), 'duplicate metadata row'
    return dict(zip(keys, rows))


def validate_metadata_extension(base_text, observed_text, profile='invalid-mark'):
    assert profile in EXTENSION_PROFILES, 'unknown extension profile'
    base, observed = metadata_rows(base_text), metadata_rows(observed_text)
    selected = EXTENSION_PROFILES[profile]
    expected = {('THROWABLE', name) for name in selected['throwables']} | {('CLASS', name) for name in selected['classes']}
    assert not expected & set(base), 'extension rows already present in base'
    assert set(observed) - set(base) == expected, 'unexpected observed metadata delta'
    assert all(observed.get(key) == row for key, row in base.items()), 'old original metadata changed or missing'
    for name, parent in selected['throwables'].items():
        throwable = observed[('THROWABLE', name)].split('\t')
        assert len(throwable) == 6 and throwable[2:5] == [name, 'java.base', 'bootstrap'], 'wrong Throwable identity/origin'
        parent_row = observed[('THROWABLE', parent)].split('\t')
        assert set(throwable[5].split(',')) == {parent} | set(parent_row[5].split(',')), 'wrong Throwable ancestry'
    for name, parent in selected['classes'].items():
        cls = observed[('CLASS', name)].split('\t')
        assert len(cls) == 10 and cls[2:8] == ['java.base', 'bootstrap', '<none>', parent, '', 'false'], 'wrong class edge/origin'
        assert re.fullmatch('[0-9a-f]{64}', cls[8]) and int(cls[9]) > 0, 'unobserved class bytes'


def verify_hashes(expected):
    assert expected == {path: sha(path) for path in expected}, 'original preparation input/tool/source drift'


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--catalogue-source',type=pathlib.Path,help='Reviewed catalogue with exactly the selected finite extension')
    parser.add_argument('--extension-profile',choices=EXTENSION_PROFILES,default='invalid-mark',help='Closed original-only extension manifest; no execution permission')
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
    assert 'JAVA_VERSION="19.0.2"' in (JDK/'release').read_text()
    registry=SNAPSHOT/'runtime/java-charset/data/registry.tsv'
    stdlib=SNAPSHOT/'src/stdlib.rs'
    base_catalogue=extract_catalogue(stdlib.read_text())
    catalogue_source=args.catalogue_source.resolve() if args.catalogue_source else stdlib
    catalogue_bytes=catalogue_source.read_bytes()
    catalogue=extract_catalogue(catalogue_bytes.decode())
    if args.catalogue_source:
        validate_catalogue_extension(base_catalogue,catalogue,args.extension_profile)
    else:
        assert args.extension_profile == 'invalid-mark', 'extension profile requires candidate catalogue'
    selected=set(catalogue['aliases'].values())
    throwables=WORK/'native-throwable-catalogue.txt'
    assert not throwables.exists(), 'Preparation output must be fresh'
    throwables.write_text('\n'.join(sorted(selected))+'\n')
    additional=WORK/'native-additional-classes.txt'
    extension=EXTENSION_PROFILES[args.extension_profile] if args.catalogue_source else {'classes':{},'throwables':{}}
    additional.write_text(''.join(name+'\n' for name in sorted(set(extension['classes'])-set(extension['throwables']))))
    manifest=json.loads((CP/'SOURCE-ROWS.json').read_text())
    assert sha(registry)==manifest[str(registry.relative_to(SNAPSHOT))]
    assert sha(stdlib)==manifest[str(stdlib.relative_to(SNAPSHOT))]
    roles,role_evidence=checkpoint_roles(CP)
    old_metadata=SNAPSHOT/'runtime/java-charset/data/original-classes.tsv'
    assert sha(old_metadata)==manifest[str(old_metadata.relative_to(SNAPSHOT))]
    guarded=[old_metadata,pathlib.Path(__file__).resolve(),ROOT/'scripts/NativeMetadataOracle.java',WORK/'NativeMetadataOracle.java',registry,stdlib,throwables,additional,
        CP/'SOURCE-ROWS.json',*role_evidence,catalogue_source,ROOT/'scripts/checkpoint_process.py',
        JDK/'bin/java',JDK/'bin/javac',JDK/'release',JDK/'lib/modules',JDK/'lib/libjava.so',JDK/'lib/server/libjvm.so']
    guarded.extend(pathlib.Path(row['path']) for row in roles.values())
    before={str(p):sha(p) for p in guarded}
    assert all(before[row['path']]==row['sha256'] for row in roles.values())
    assert before[str(ROOT/'scripts/NativeMetadataOracle.java')]==before[str(WORK/'NativeMetadataOracle.java')], 'oracle copy differs from guarded source'
    assert before[str(catalogue_source)]==hashlib.sha256(catalogue_bytes).hexdigest(), 'catalogue changed before guard capture'
    expected=set(line.split('\t')[0] for line in registry.read_text().splitlines() if not line.startswith('#'))
    assert len(expected)==173
    commands=[]
    compiled_oracle=None
    def guard():
        verify_hashes(before)
        if compiled_oracle is not None:
            assert compiled_oracle=={str(p):sha(p) for p in (WORK/'classes').rglob('*.class')}, 'compiled oracle census/content drift'
    def run(label,argv):
        guard()
        env={k:v for k,v in os.environ.items() if k not in ('JAVA_TOOL_OPTIONS','JDK_JAVA_OPTIONS','JDK_JAVAC_OPTIONS','_JAVA_OPTIONS','CLASSPATH','LD_PRELOAD','LD_AUDIT')}
        env.update(PATH='/usr/bin:/bin',JAVA_HOME=str(JDK),LANG='C.UTF-8',LC_ALL='C.UTF-8',RUST_MIN_STACK='8388608')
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
        run('original-'+str(attempt),[str(JDK/'bin/java'),'-Xss8m','-cp',str(WORK/'classes'),'NativeMetadataOracle',str(registry),str(throwables),str(additional)])
    assert (WORK/'original-1.stdout').read_bytes()==(WORK/'original-2.stdout').read_bytes()
    rows=[line.split('\t') for line in (WORK/'original-1.stdout').read_text().splitlines()]
    assert all(r[0] in ('CHARSET','CLASS','DATE','THROWABLE','CONTROL') and len(r)==(10 if r[0]=='CLASS' else 7) for r in rows), 'unexpected original oracle row'
    assert len({(r[0],r[1]) for r in rows})==len(rows), 'duplicate original oracle row'
    profiles={r[1]:{'class':r[2],'module':r[3],'loader':r[4],'loader_class':r[5],'parents':r[6].split(',') if r[6] else []} for r in rows if r[0]=='CHARSET'}
    assert set(profiles)==expected
    class_rows={r[1]:{'interface':r[2]=='true','module':r[3],'loader':r[4],'loader_class':r[5],'superclass':r[6],'interfaces':r[7].split(',') if r[7] else [],'class_byte_sha256':r[8],'class_byte_count':int(r[9])} for r in rows if r[0]=='CLASS'}
    other={kind:[{'selected':r[1],'class':r[2],'module':r[3],'loader':r[4],'loader_class':r[5],'parents':r[6].split(',') if r[6] else []} for r in rows if r[0]==kind] for kind in ('DATE','THROWABLE','CONTROL')}
    assert len(other['THROWABLE'])==len(selected)-1 and len(other['CONTROL'])==1
    compiled=compiled_oracle
    guard()
    result={'scope':'ORIGINAL_ONLY_FINITE_JDK_METADATA_NOT_NATIVE_PARITY_OR_EXECUTABLE_LOADING','jdk':'19.0.2','canonical_charset_count':len(profiles),'throwable_count':len(other['THROWABLE']),'observed_class_count':len(class_rows),'catalogue_provenance':{'base_source':str(stdlib),'base_sha256':sha(stdlib),'selected_source':str(catalogue_source),'selected_sha256':sha(catalogue_source),'base_catalogue':base_catalogue,'selected_catalogue':catalogue,'checkpoint_roles':roles},'profiles':profiles,'classes':class_rows,**other,'commands':commands,'guarded_inputs_sha256':before,'compiled_oracle_sha256':compiled,'repeat_outputs_equal':True,'output_sha256':sha(WORK/'original-1.stdout'),'final_guards_equal':True,'all_started_children_reaped':all(c['outcome']['direct_child_reaped'] for c in commands),'limitations':'Original-only canonical profile/class metadata observations; no native loading/initialization/constructor/invocation authority, no owned javac profile widening. Native Throwable catalogue census includes Object as a separate control; current facts/backend selection must be replayed before admitting any native origin row.'}
    result['extension_profile']=args.extension_profile if args.catalogue_source else None
    result['additional_class_identities']=sorted(set(extension['classes'])-set(extension['throwables']))
    result['environment']={'RUST_MIN_STACK':'8388608','java_stack_option':'-Xss8m'}
    metadata=[]
    for canonical,row in sorted(profiles.items()):
        metadata.append('\t'.join(['CHARSET',canonical,row['class'],row['module'],row['loader'],','.join(row['parents'])]))
    for kind in ('THROWABLE','DATE'):
        for row in other[kind]:
            metadata.append('\t'.join([kind,row['selected'],row['class'],row['module'],row['loader'],','.join(row['parents'])]))
    for name,row in sorted(class_rows.items()):
        metadata.append('\t'.join(['CLASS',name,row['module'],row['loader'],row['loader_class'],row['superclass'],','.join(row['interfaces']),str(row['interface']).lower(),row['class_byte_sha256'],str(row['class_byte_count'])]))
    serialized='\n'.join(metadata)+'\n'
    if args.catalogue_source:
        validate_metadata_extension(old_metadata.read_text(),serialized,args.extension_profile)
    else:
        assert metadata_rows(old_metadata.read_text())==metadata_rows(serialized), 'frozen original metadata rows changed'
    (WORK/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps({k:result[k] for k in ('scope','canonical_charset_count','throwable_count','observed_class_count','repeat_outputs_equal','final_guards_equal','all_started_children_reaped')}))
    print('RESULT_SHA256',sha(WORK/'RESULT.json'))
    headers=['#schema=java-native-original-classes-v1','#jdk_version=19.0.2',
        '#preparation_result_sha256='+sha(WORK/'RESULT.json'),
        '#oracle_source_sha256='+sha(WORK/'NativeMetadataOracle.java'),
        '#oracle_class_sha256='+compiled[str(WORK/'classes/NativeMetadataOracle.class')],
        '#registry_sha256='+sha(registry),'#native_catalogue_source_sha256='+sha(catalogue_source),
        '#jdk_modules_sha256='+sha(JDK/'lib/modules')]
    serialized='\n'.join(headers+metadata)+'\n'
    (WORK/'original-classes.tsv').write_text(serialized)
    guard()
    print('METADATA_SHA256',sha(WORK/'original-classes.tsv'))

if __name__ == '__main__':
    main()
