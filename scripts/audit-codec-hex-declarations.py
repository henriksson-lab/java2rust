#!/usr/bin/env python3
"""Cross-reference an authenticated complete Hex checkpoint; never grant body admission."""
import argparse,csv,json,re,hashlib,collections,pathlib
if not __debug__:raise SystemExit('Run without Python optimization: assertion gates are mandatory')
ap=argparse.ArgumentParser(description=__doc__)
for name in ('baseline','parity','out','expect-cli-sha256','expect-regular-sha256','expect-baseline-receipt-sha256','expect-parity-receipt-sha256','expect-production-ids-sha256'):
 ap.add_argument('--'+name,required=True)
for name in ('successful','throwing'):
 ap.add_argument('--'+name+'-charset-parity')
 ap.add_argument('--expect-'+name+'-charset-parity-receipt-sha256')
args=ap.parse_args()
B=pathlib.Path(args.baseline).resolve();P=pathlib.Path(args.parity).resolve();Q=pathlib.Path(args.out).resolve()
assert not Q.exists(), 'Refusing to overwrite an existing ledger'
assert Q != B and Q != P and B not in Q.parents and P not in Q.parents, 'Output must be outside frozen evidence trees'
for name,value in vars(args).items():
 if name.startswith('expect_') and value is not None:assert re.fullmatch('[0-9a-f]{64}',value),(name,'must be a SHA256')
G=B/'translation/generated-crate/src/generated'
def sha(x):return hashlib.sha256(x).hexdigest()
def artifact(p):return {'path':str(p),'sha256':sha(p.read_bytes())}
def mask(s):
 # Preserve offsets/newlines while excluding quoted braces and comments. Rust lifetimes are not char literals.
 pat=r'//[^\n]*|/\*[\s\S]*?\*/|"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])\''
 return re.sub(pat,lambda m:''.join('\n' if c=='\n' else ' ' for c in m[0]),s)
def endbrace(m,start):
 n=0
 for i in range(start,len(m)):
  if m[i]=='{':n+=1
  elif m[i]=='}':
   n-=1
   if n==0:return i+1
 raise ValueError('unbalanced')
def loc(p,s,a,b):return {'path':str(p),'start_line':s.count('\n',0,a)+1,'end_line':s.count('\n',0,b-1)+1,'sha256_utf8':sha(s[a:b].encode()),'text':s[a:b]}
def snake(s):return re.sub(r'([A-Z])',lambda m:'_'+m[0].lower(),s).lstrip('_')
def funcs(p,owner):
 s=p.read_text();m=mask(s);out={}
 # Select exact inherent impl OR trait before finding method names. Thus helpers elsewhere cannot match.
 blocks=[]
 for mt in re.finditer(r'\b(?:impl\s+'+re.escape(owner)+r'|pub\s+trait\s+'+re.escape(owner)+r')\s*\{',m):
  a=m.index('{',mt.start());blocks.append((a,endbrace(m,a)))
 for a,b in blocks:
  q=a+1
  while q<b-1:
   mt=re.search(r'(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)(?:\s*<[^\n]*>)?\s*\(',m[q:b])
   if not mt:break
   st=q+mt.start();name=mt[1];head=q+mt.end();tail=re.search(r'[;{]',m[head:b]);assert tail
   split=head+tail.start();en=endbrace(m,split) if m[split]=='{' else split+1
   v=loc(p,s,st,en);v['signature']=s[st:split].strip();v['body_or_declaration']='body' if m[split]=='{' else 'abstract_signature';v['symbol']=owner+'::'+name
   out.setdefault(name,[]).append(v);q=en
 return out
D=json.loads((B/'original-declarations.json').read_text());R=json.loads((B/'RESULT.json').read_text());pr=json.loads((P/'RESULT.json').read_text())
# Authenticate terminal receipts and actual producer bytes before any mappings.
assert sha((B/'RESULT.json').read_bytes())==args.expect_baseline_receipt_sha256
assert sha((P/'RESULT.json').read_bytes())==args.expect_parity_receipt_sha256
for receipt in (R,pr):
 assert receipt['final_guards_equal'] is True and receipt['all_started_children_reaped'] is True
 assert receipt['native_translation_accepted'] is False
assert R['status']=='COMPLETE_NATIVE_FULL_CLOSURE_COMPILE_DIAGNOSTIC_NOT_EXECUTION_ACCEPTANCE'
assert pr['status']=='PASS_CODEC_HEX15935_DIAGNOSTIC_NOT_BODY_ADMISSION'
expected_roles={'cli':args.expect_cli_sha256,'regular-rlib':args.expect_regular_sha256}
assert pr['baseline']==str(B) and pr['exact_rows']==15935
verified_roles={}
for role,digest in expected_roles.items():
 roledata=R['producer_roles'][role];assert roledata['sha256']==digest
 assert pr['roles'][role]['sha256']==digest and pr['roles'][role]['path']==roledata['path']
 assert artifact(pathlib.Path(roledata['path']))['sha256']==digest
 verified_roles[role]={'path':roledata['path'],'receipt_sha256':digest,'actual_sha256':digest,'actual_bytes_verified':True}
assert R['backend']=='Native' and R['initial_guards_equal'] is True
assert R['corpus']['commit']=='965109705c5236b05011e1c45f47d991abfa521e'
assert R['pipeline_status_census_valid'] is True and R['pipeline_summary_producer_matches_roles_cli'] is True
assert R['original_declarations']['sha256']==sha((B/'original-declarations.json').read_bytes())
assert pathlib.Path(R['original_declarations']['path']).resolve()==(B/'original-declarations.json')
assert D['metadata_valid'] is True and D['analyze_success'] is True and not D['row_validation_issues']
for receipt in (R,pr):
 assert receipt['commands']
 for command in receipt['commands']:
  outcome=command['outcome'];assert outcome['exit_code']==0 and outcome['started'] is True and outcome['direct_child_reaped'] is True
  if receipt is R:assert command['guards_equal'] is True
assert pr['verified_cases'] and sum(x['exact_rows'] for x in pr['verified_cases'])==15935
assert all(x['stderr_sha256']==sha(b'') for x in pr['verified_cases'])
assert pr['launch_cases']==[{'name':'default','arguments':[]}]
assert len(pr['verified_cases'])==1 and pr['verified_cases'][0]['name']=='default'
parity_artifacts={name:artifact(P/name) for name in ('original.stdout','native.stdout','original.stderr','native.stderr','diff.txt')}
original_stdout=(P/'original.stdout').read_bytes();native_stdout=(P/'native.stdout').read_bytes()
assert original_stdout==native_stdout and len(original_stdout.splitlines())==15935
assert sha(original_stdout)==pr['verified_cases'][0]['stdout_sha256']
assert all((P/name).read_bytes()==b'' for name in ('original.stderr','native.stderr','diff.txt'))
assert R['generated_evidence']['files']==pr['generated_manifest']
root=pathlib.Path(R['generated_evidence']['path']).resolve();assert root==G.parent.parent
# Bind every assembled artifact, not the preassembly rust_hash column.
for rel,digest in R['generated_evidence']['files'].items():
 p=root/rel;assert p.is_relative_to(root) and artifact(p)['sha256']==digest,(rel,'assembled artifact changed')
rows=[x for x in D['explicit_rows'] if x['relative_path'].startswith('src/main/java/')]
observer_rows=[x for x in D['explicit_rows'] if x['relative_path']=='acceptance/CodecHexOracle.java']
assert len(rows)==65 and len(observer_rows)==41
custom_contracts={
 'successful': ('CodecHexSuccessfulCharsetOracle.java', 32, '7feb6a54334edd5e5693b31b47dcf07c8831d72aabc2020c241878ca0ce755b8',
    'CODEC_HEX_SUCCESSFUL_CHARSET3', b'delegate=true\nsource-coder-and-retained-array=true\nnull-factory-order=true\n'),
 'throwing': ('CodecHexKnownCharsetOracle.java', 11, 'd5293a9d0177ac61c9f15b697066706e244003a03f50e1a312f14417d4870a07',
    'CODEC_HEX_THROWING_CHARSET7', b'identity=true\nempty-decode=0,0\nempty-encode=signal,1\nbyte-and-string-encode=signal,4\nbyte-decode=signal,1\nbuffer-decode=signal,2,2\nbuffer-encode=signal,5,1\n'),
}
custom={}
for key,(filename,census,digest,code,stdout) in custom_contracts.items():
 location=getattr(args,key+'_charset_parity'); receipt_digest=getattr(args,'expect_'+key+'_charset_parity_receipt_sha256')
 assert bool(location)==bool(receipt_digest), key
 relative='acceptance/'+filename
 assert bool(location)==(relative in R['extensions']), (key,'observer receipt and generated closure must agree')
 if not location:continue
 directory=pathlib.Path(location).resolve()
 assert Q != directory and directory not in Q.parents
 p=directory/'RESULT.json'
 receipt=artifact(p);assert receipt['sha256']==receipt_digest
 detail=json.loads(p.read_text())
 assert detail['status']=='PASS_'+code+'_DIAGNOSTIC_NOT_BODY_ADMISSION'
 assert detail['final_guards_equal'] is True and detail['all_started_children_reaped'] is True
 assert detail['baseline']==str(B) and detail['roles']==pr['roles']
 assert detail['generated_manifest']==R['generated_evidence']['files']
 assert detail['exact_rows']==len(stdout.splitlines()) and detail['launch_cases']==[{'name':'default','arguments':[]}]
 assert detail['verified_cases'][0]['stdout_sha256']==sha(stdout)
 for name in ('original.stdout','native.stdout'):
  assert (directory/name).read_bytes()==stdout
 for name in ('original.stderr','native.stderr','diff.txt'):
  assert (directory/name).read_bytes()==b''
 assert R['extensions'][relative]['sha256']==digest and artifact(B/'staged'/relative)['sha256']==digest
 declarations=[x for x in D['explicit_rows'] if x['relative_path']==relative]
 assert len(declarations)==census
 custom[key]={'source_relative':relative,'source':artifact(B/'staged'/relative),
              'receipt':receipt,'exact_rows':detail['exact_rows'],
              'declarations':len(declarations),'observer_artifacts':{
                 name:artifact(directory/name) for name in ('original.stdout','native.stdout','original.stderr','native.stderr','diff.txt')}}
assert set(R['extensions'])=={'acceptance/CodecHexOracle.java',*(probe['source_relative'] for probe in custom.values())}
explicit_count=106+sum(probe['declarations'] for probe in custom.values())
assert len(D['explicit_rows'])==explicit_count
ids=[x['id_sha256'] for x in rows];assert len(set(ids))==65
production_ids_sha256=sha(('\n'.join(sorted(ids))+'\n').encode())
assert production_ids_sha256==args.expect_production_ids_sha256,'Pinned original declaration ID set mismatch'
assert len({x['id_sha256'] for x in D['explicit_rows']})==explicit_count
manifest=list(csv.DictReader((B/'translation/batch-manifest.tsv').open(),delimiter='\t'))
assert len(manifest)==11+len(custom)
source_map={}
for entry in manifest:
 source=pathlib.Path(entry['source']).resolve();generated=pathlib.Path(entry['rust_path']).resolve()
 assert source.is_relative_to(B/'staged') and generated.is_relative_to(G)
 rel=str(source.relative_to(B/'staged'));assert rel not in source_map
 source_map[rel]=generated
assert set(source_map)=={u['relative_path'] for u in D['inputs']}
files={}
for x in rows:
 owner=x['owner_binary'].split('.')[-1];p=source_map[x['relative_path']]
 assert owner not in files or files[owner]==p
 files[owner]=p
owners={x['owner_binary'].split('.')[-1] for x in rows}
F={o:funcs(files[o],o) for o in owners}
obs=source_map['acceptance/CodecHexOracle.java'];OF=funcs(obs,'CodecHexOracle');os=obs.read_text()
jp=B/'staged/acceptance/CodecHexOracle.java';js=jp.read_text();jm=mask(js);JF={}
for mt in re.finditer(r'(?m)^\s*(?:private|public|protected)\s+(?:static\s+)?[\w<>\[\].]+\s+(\w+)\s*\([^\n]*\)\s*(?:throws[^\n{]*)?\{',jm):
 a=jm.index('{',mt.start());JF[snake(mt[1])]=loc(jp,js,mt.start(),endbrace(jm,a))
def formals(desc):
 s=desc[1:desc.index(')')];out=[]
 while s:
  arr=''
  while s.startswith('['):arr+='array_';s=s[1:]
  if s.startswith('L'):
   i=s.index(';');v=s[1:i].split('/')[-1];s=s[i+1:]
   v={'ByteBuffer':'byte_buffer','Charset':'charset','String':'string','Object':'object','Throwable':'throwable'}.get(v,snake(v))
  else:v={'B':'byte','C':'char','Z':'boolean','I':'int','J':'long','D':'double','F':'float','S':'short'}[s[0]];s=s[1:]
  out.append(v+('_array'*(len(arr)//6)))
 return out
def symbols(x):
 o=x['owner_binary'].split('.')[-1];name=x['name'];kind=x['kind'];fs=formals(x['erased_descriptor']) if kind in ('method','constructor') else []
 if kind=='constructor':return ['new'+('' if not fs else '_'+('_'.join(fs)))]
 if kind=='method':
  base=snake(name)
  if o=='Hex':
   if name in ('encodeHex','decodeHex','encodeHexString') or name in ('encode','decode'):base+='_'+('_'.join(fs))
   if name=='toString':return ['to_string_with_outer']
   return [base]+([base+'_with_outer'] if base+'_with_outer' in F[o] else [])
  if o in ('BinaryDecoder','BinaryEncoder'):base+='_byte_array'
  return [base]
 if kind=='field':return ['__static_'+name,'__set_static_'+name] if name!='charset' and name!='serialVersionUID' else []
 return []
# Bounded exact-call graph. Dynamic/interface calls are separately listed rather than inferred as exact native dispatch.
allf={v['symbol']:v for o,ff in F.items() for vv in ff.values() for v in vv}
allf.update({v['symbol']:v for vv in OF.values() for v in vv})
edges={}
for key,v in allf.items():
 owner=key.split('::')[0]
 edges[key]=set((owner if o=='Self' else o)+'::'+n for o,n in re.findall(r'\b(\w+)::(\w+)\s*(?:::<[^\n]*?>)?\s*\(',mask(v['text']))) & set(allf)
def witnesses(targets):
 direct=[];indirect=[]
 for name,vv in OF.items():
  for v in vv:
   src=v['symbol'];todo=[src];seen=set();found=[]
   while todo:
    cur=todo.pop()
    if cur in seen:continue
    seen.add(cur)
    if cur in targets:found.append(cur)
    todo.extend(edges.get(cur,set())-seen)
   if not found:continue
   lines=[]
   for i,line in enumerate(v['text'].splitlines(),v['start_line']):
    if any(re.search(r'\b'+re.escape(t)+r'\s*\(',line) for t in targets):lines.append({'line':i,'text':line})
   item={'generated_observer_method':name,'observer_method_span':{k:val for k,val in v.items() if k not in ('text',)},'target_symbols_reachable':sorted(found),'direct_call_lines':lines,'java_observer_method':JF.get(name),'execution_status':'STATIC_ASSOCIATION_IN_AUTHENTICATED_PASSING_OBSERVER_NOT_BODY_ADMISSION_NO_BRANCH_TRACE'}
   (direct if lines else indirect).append(item)
 return {'direct':direct,'indirect':indirect}
def deps(x):
 o=x['owner_binary'].split('.')[-1];name=x['name'];d=x['erased_descriptor']
 if o.endswith('Exception'):return ['SOURCE Throwable header/identity and exact class ancestry','native Exception constructor state and virtual text/getter dispatch','nullable UTF16 String/cause and Result propagation'] if x['kind']!='field' else ['compile-time i64 constant; no serialization execution grant']
 if o=='CharEncoding':return ['class initialization','six mandatory StandardCharsets descriptor/name identity','nullable UTF16 String']
 if o!='Hex':return ['generated interface dispatch adapters','nullable arrays/Object erasure and exact returned array kind']
 a=['source owner/class initialization and exact member selection']
 if name in ('getCharset','getCharsetName') or x['kind']=='constructor' or name in ('encode','decode','charset','DEFAULT_CHARSET','DEFAULT_CHARSET_NAME'):a+=['retained Charset descriptor identity/finite native registry','String UTF16/charset encode-decode and replacement/BOM rules']
 if name=='toString':a+=['Object super.toString class/hash identity','Charset cached canonical-name text','UTF16 string concatenation']
 if '[B' in d or '[C' in d or name.startswith(('encode','decode','toDigit','toAlphabet','DIGITS')):a+=['shared primitive-array identity/aliasing/index/null/partial-write semantics','Java integer operations and source exception timing']
 if 'ByteBuffer' in d or name=='toByteArray':a+=['ByteBuffer live state/backing array/arrayOffset/slice/readonly/direct semantics']
 if name in ('decodeHex','toDigit'):a+=['JDK19 Character.digit UTF16-unit table and radix16','DecoderException checked message/cause']
 if name in ('encode','decode') and 'Object' in d:a+=['positive runtime class/provider selection','native Object/interface/primitive-array casts and authenticated CCE origin']
 return a
ledger=[]
for x in rows:
 o=x['owner_binary'].split('.')[-1];p=files[o];s=p.read_text();m=mask(s);maps=[];syms=symbols(x)
 for n in syms:
  assert n in F[o],(o,n,x['erased_descriptor'])
  assert len(F[o][n])==1,(o,n,'ambiguous')
  maps+=F[o][n]
 special=[]
 if x['kind']=='type':
  mt=re.search(r'\bpub\s+(?:struct|trait)\s+'+o+r'\s*\{',m);assert mt
  special=[loc(p,s,mt.start(),endbrace(m,m.index('{',mt.start())))];special[0]['mapping_role']='exact source owner declaration'
 if x['kind']=='field' and x['name'] in ('charset','serialVersionUID'):
  # Select the exact owner struct/impl before searching field or constant spelling.
  scope_pattern=r'\bpub\s+struct\s+'+re.escape(o)+r'\s*\{' if x['name']=='charset' else r'\bimpl\s+'+re.escape(o)+r'\s*\{'
  pattern=r'(?m)^\s*(?:pub\(crate\)\s+)?charset\s*:[^\n]+' if x['name']=='charset' else r'(?m)^\s*const\s+serial_version_u_i_d\s*:[^\n]+'
  matches=[]
  for owner_match in re.finditer(scope_pattern,m):
   start=m.index('{',owner_match.start());end=endbrace(m,start)
   for field_match in re.finditer(pattern,s[start+1:end-1]):
    matches.append(loc(p,s,start+1+field_match.start(),start+1+field_match.end()))
  assert len(matches)==1,(o,x['name'],'missing/ambiguous owner field');special=matches
 if x['kind']=='field' and x['name'] not in ('charset','serialVersionUID'):
  init=F[o]['__java_class_init_body'][0];line=next(({'line':i,'text':l} for i,l in enumerate(init['text'].splitlines(),init['start_line']) if 'Self::__set_static_'+x['name']+'(' in l),None);assert line
  special.append({'mapping_role':'initializer in exact owner class-init body',**line,'path':str(p)})
 targets={v['symbol'] for v in maps}
 # Field usage: initializer and static getter; instance charset observed through exact owner getters/ctors.
 if x['kind']=='field' and x['name']=='charset':targets={'Hex::get_charset_with_outer','Hex::get_charset_name_with_outer','Hex::new_charset','Hex::to_string_with_outer'}
 if x['kind']=='type':targets={k for k in allf if k.startswith(o+'::') and not k.endswith('::__java_class_init')}
 ev=witnesses(targets)
 # Abstract interface evidence from exact trait-qualified emitted calls in observer; no same-name global matches.
 trait_lines=[]
 if x['kind']=='method' and o in ('Encoder','Decoder','BinaryEncoder','BinaryDecoder'):
  for n in syms:
   for i,l in enumerate(os.splitlines(),1):
    if re.search(r'\b'+o+'::'+n+r'\s*\(',l):trait_lines.append({'path':str(obs),'line':i,'text':l})
 status='MAPPED_CURRENT_COMPILED_NOT_BODY_ADMISSION'
 if x['kind']=='field' and x['name']=='serialVersionUID':status='MAPPED_EXACT_CONSTANT_NO_RUNTIME_SERIALIZATION_CLAIM'
 ledger.append({'original_declaration':x,'original_java_reference':{'path':str(B/'staged'/x['relative_path']),'span':x['span'],'body_or_initializer_span':x['body_or_initializer_span']},'generated_owner_artifact':artifact(p),'generated_exact_members':maps,'generated_special_mapping':special,'mapping_method':'Original binary owner first; exact erased formal descriptor mapped to emitted overload name; exact inherent impl/trait only. Complete signature and body span retained; no global same-name count.','observer_evidence':ev,'interface_dispatch_observer_lines':trait_lines,'dependency_families':deps(x),'proof_status':status,'unproved_obligations':['Per-declaration semantic/body admission and selected-runtime/data closure remain unaudited by this preparation.','Static reachability is not per-branch execution instrumentation; authenticated passing cannot discharge arbitrary source callback/subclass behavior.']+(['Cause-only constructor Result/class-tagging shape is checked separately below; this does not prove arbitrary source virtual callbacks.'] if x['kind']=='constructor' and x['erased_descriptor']=='(Ljava/lang/Throwable;)V' and o.endswith('Exception') else [])})
units=[]
for u in D['inputs']:
 if not u['relative_path'].startswith('src/main/java/'):continue
 us=[r for r in ledger if r['original_declaration']['relative_path']==u['relative_path']]
 units.append({'original_unit':u,'verified_actual_source_sha256':sha((B/'staged'/u['relative_path']).read_bytes()),'declaration_count':len(us),'declaration_ids':[r['original_declaration']['id_sha256'] for r in us],'disposition':'package-info retained: zero source declarations; package annotations/documentation are not algorithm bodies' if u['package_info'] else 'all explicit source declarations retained'})
counts=dict(collections.Counter(x['kind'] for x in rows));assert counts=={'type':8,'method':32,'field':13,'constructor':12};assert len(units)==10 and sum(u['original_unit']['package_info'] for u in units)==2
out={'schema':'codec-hex-original-declaration-ledger-v1','purpose':'CURRENT_FINITE_STATIC_ASSOCIATIONS_NOT_BODY_ADMISSION','native_translation_accepted':False,'original_pin':R['corpus']['commit'],'baseline_receipt':artifact(B/'RESULT.json'),'parity_receipt':artifact(P/'RESULT.json'),'census_artifact':artifact(B/'original-declarations.json'),'production_ids_sha256':production_ids_sha256,'producer_label':'CALLER_SELECTED_AUTHENTICATED_CURRENT_CHECKPOINT_NOT_BODY_ADMISSION','producer_role':R['producer_roles']['cli'],'producer_sha_matches_expected':True,'baseline_status':R['status'],'parity_status':pr['status'],'observer_source':artifact(jp),'observer_generated':artifact(obs),'counts':counts,'total_declarations':len(rows),'observer_declarations':len(observer_rows),'unit_count':len(units),'units':units,'declarations':ledger,'limitations':['Read-only cross-reference of existing terminal artifacts; no compilation or emission performed.','Finite static associations are NOT_BODY_ADMISSION and not execution instrumentation.','Typed dynamic callsite evidence below records exact syntax/adapters only, not inferred target execution.','No automatic native-body or shared-runtime/data grant follows from generated code, original metadata or static call reachability.','Complete runtime support includes diagnostic facades; selected production paths require separate admission.','Finite charset deployment, known compiled callbacks and open-world future provider execution remain distinct.']}
# Attach deployment conditions to the original declarations that expose them.
# Keep the boundary separate from the finite compile and parity evidence.
boundaries = {
 'future_charset_provider': {
   'status': 'UNSUPPORTED_OPEN_WORLD_EXECUTABLE_INPUT',
   'code_path': 'Hex(String) calls Charset.forName before assigning the Charset field.',
   'required_executable_input': 'Discovery, initialization, and provider callbacks from any CharsetProvider added after translation.',
   'native_alternative': 'Compile and register each additional provider and its factories, or supply an equivalent native provider ABI.',
   'deployment_assumption': 'JDK19 ordinary classpath using the captured built-in registry, with no additional runtime providers.',
 },
 'future_charset_object': {
   'status': 'UNSUPPORTED_OPEN_WORLD_EXECUTABLE_INPUT',
   'code_path': 'Hex(Charset) retains the original Charset; its String conversions invoke newEncoder/newDecoder and callbacks.',
   'required_executable_input': 'The future Charset class, coder methods, initialization, and their dependencies.',
   'native_alternative': 'Translate and link the provider class and its factory/coder closure, or supply a native provider implementing the same contract.',
   'deployment_assumption': 'Every supplied Charset has native execution through the compiled class closure or the supported runtime registry.',
 },
 'future_throwable_cause': {
   'status': 'UNSUPPORTED_OPEN_WORLD_EXECUTABLE_INPUT',
   'code_path': 'The cause-only EncoderException and DecoderException constructors use the cause virtual toString for the message.',
   'required_executable_input': 'A future Throwable subclass override and its dependencies.',
   'native_alternative': 'Translate the subclass and emit the owning Throwable adapter including its toString implementation.',
   'deployment_assumption': 'Each supplied cause uses the native JDK Throwable implementation or a linked compiled SOURCE implementation.',
 },
}
conversion_methods = {
 ('decode', '([B)[B'),
 ('decode', '(Ljava/nio/ByteBuffer;)[B'),
 ('decode', '(Ljava/lang/Object;)Ljava/lang/Object;'),
 ('encode', '([B)[B'),
 ('encode', '(Ljava/nio/ByteBuffer;)[B'),
 ('encode', '(Ljava/lang/Object;)Ljava/lang/Object;'),
}
for entry in ledger:
 x = entry['original_declaration']
 member = (x['name'], x['erased_descriptor'])
 owner = x['owner_binary'].rsplit('.', 1)[-1]
 affected = []
 if owner == 'Hex':
  if member == ('<init>', '(Ljava/lang/String;)V'):
   affected.append('future_charset_provider')
  if member == ('<init>', '(Ljava/nio/charset/Charset;)V'):
   affected.append('future_charset_object')
  if member in conversion_methods:
   affected.extend(('future_charset_provider', 'future_charset_object'))
 if owner in ('EncoderException','DecoderException') and member == ('<init>', '(Ljava/lang/Throwable;)V'):
  affected.append('future_throwable_cause')
 entry['deployment_boundaries'] = affected
for name, boundary in boundaries.items():
 boundary['affected_entry_points'] = [
  {'owner': x['owner_binary'], 'name': x['name'], 'descriptor': x['erased_descriptor'],
   'source_path': x['relative_path'], 'line': x['span']['start_line'], 'id_sha256': x['id_sha256']}
  for entry in ledger if name in entry['deployment_boundaries'] for x in [entry['original_declaration']]
 ]
 assert boundary['affected_entry_points']
out['deployment_boundaries'] = boundaries

# Explicit adapter witnesses: receiver types and Java signatures are checked here rather than guessing from a method spelling.
# The mixed packet can require a retained mutable Hex owner. Both physical
# handles must still contain the exact generated Hex declaration.
hex_rc=r'std::rc::Rc<(?:Hex|std::cell::RefCell<Hex>)>'
for row in out['declarations']:
 x=row['original_declaration'];o=x['owner_binary'].split('.')[-1]
 source=(B/'staged'/x['relative_path']).read_text();span=x['span'];exact=source.encode('utf-16-le')[span['start_utf16']*2:span['end_utf16']*2].decode('utf-16-le')
 assert sha(exact.encode())==span['sha256_utf8'];assert sha(source.encode())==x['source_sha256']
 row['original_java_reference']['verified_span_replay_sha256']=sha(exact.encode())
 row['original_java_reference']['declaration_text']=exact
 row['explicit_adapter_witnesses']=[]
 if o in ('Encoder','Decoder','BinaryEncoder','BinaryDecoder'):
  n=('encode' if 'Encoder' in o else 'decode')+('_byte_array' if o.startswith('Binary') else '')
  hp=files['Hex'];hs=hp.read_text();hm=mask(hs)
  for mt in re.finditer(r'\bimpl\s+'+o+r'\s+for\s+(?:Hex|'+hex_rc+r'|__JavaSharedHexAs'+re.escape(o)+r')\s*\{',hm):
   en=endbrace(hm,hm.index('{',mt.start()));row['explicit_adapter_witnesses'].append({'role':'exact generated interface adapter for the Hex owner',**loc(hp,hs,mt.start(),en)})
  method='raw_case' if o.startswith('Binary') else ('erased_encode' if o=='Encoder' else 'erased_decode')
  v=OF[method][0];lines=[{'line':i,'text':l} for i,l in enumerate(v['text'].splitlines(),v['start_line']) if '.'+n+'(' in l]
  assert lines,(o,n)
  row['explicit_adapter_witnesses'].append({'role':'typed dynamic interface invocation in authenticated passing observer; exact trait receiver established by signature or local Box<dyn Trait> declaration','generated_observer_method':v['signature'],'generated_path':str(obs),'invocations':lines,'java_observer_method':JF[method],'status':'STATIC_TYPED_CALLSITE_WITH_PASSING_OBSERVER_NOT_PER_BRANCH_TRACE'})
 if o=='Hex' and x['name']=='toString':
  hp=files['Hex'];hs=hp.read_text();hm=mask(hs);mt=re.search(r'impl JavaArraysDeepToStringElement for '+hex_rc+r'\s*\{',hm);assert mt
  row['explicit_adapter_witnesses'].append({'role':'exact owner protocol adapter forwards to Hex::to_string_with_outer',**loc(hp,hs,mt.start(),endbrace(hm,hm.index('{',mt.start())))})
  for method in ('charset_case','null_charset_paths'):
   # Current observer calls charsetCase, whose emitted snake_case preserves the exact owner context.
   if method not in OF:continue
   v=OF[method][0];lines=[{'line':i,'text':l} for i,l in enumerate(v['text'].splitlines(),v['start_line']) if 'JavaArraysDeepToStringElement::java_object_display_result' in l]
   if lines:row['explicit_adapter_witnesses'].append({'role':'Object text protocol call on the owning Hex local with relational class/hash/charset text','generated_path':str(obs),'generated_observer_method':v['signature'],'invocations':lines,'java_observer_method':JF.get(method)})
  # Include every exact Hex text-contract witness even when method name differs from preparation naming.
  for name,vv in OF.items():
   for v in vv:
    lines=[{'line':i,'text':l} for i,l in enumerate(v['text'].splitlines(),v['start_line']) if 'JavaArraysDeepToStringElement::java_object_display_result' in l and ('/text-contract' in l or '/text-stable' in l)]
    if lines:row['explicit_adapter_witnesses'].append({'role':'Hex relational toString contract; static method context retained','generated_path':str(obs),'generated_observer_method':v['signature'],'invocations':lines,'java_observer_method':JF.get(name)})
for u in out['units']:
 assert u['verified_actual_source_sha256']==u['original_unit']['sha256']
 p=u['original_unit']['relative_path']
 if u['original_unit']['package_info']:
  unitfile=source_map[p]
 else:unitfile=files[pathlib.Path(p).stem]
 u['generated_unit']=artifact(unitfile)
out['batch_manifest']=artifact(B/'translation/batch-manifest.tsv')
out['parity_artifacts']=parity_artifacts
out['custom_charsets']=custom
for probe in custom.values():
 probe['generated']=artifact(source_map[probe['source_relative']])
out['verified_actual_producer_roles']=verified_roles
out['source_cause_constructor_emission_check']=[]
for row in out['declarations']:
 x=row['original_declaration']
 if x['kind']=='constructor' and x['erased_descriptor']=='(Ljava/lang/Throwable;)V':
  member=row['generated_exact_members'][0]
  assert '-> Result<' in member['signature']
  assert 'from_cause_constructor_result(' in member['text']
  assert ')?.with_runtime_class_info(' in member['text']
  assert 'return Ok(__java_self);' in member['text']
  out['source_cause_constructor_emission_check'].append({'original_id':x['id_sha256'],'owner':x['owner_binary'],'generated_symbol':member['symbol'],'body_sha256':member['sha256_utf8'],'checked_result_before_class_tagging':True,'status':'STATIC_EMISSION_CHECK_AND_WHOLE_CLOSURE_COMPILE_NOT_GENERAL_CALLBACK_EXECUTION_PROOF'})
assert len(out['source_cause_constructor_emission_check'])==2
# Re-read immutable inputs and producer bytes before publishing a single output.
assert artifact(B/'RESULT.json')['sha256']==args.expect_baseline_receipt_sha256
assert artifact(P/'RESULT.json')['sha256']==args.expect_parity_receipt_sha256
assert artifact(B/'original-declarations.json')==out['census_artifact']
for role,digest in expected_roles.items():
 assert artifact(pathlib.Path(R['producer_roles'][role]['path']))['sha256']==digest
for row in out['declarations']:
 assert artifact(pathlib.Path(row['generated_owner_artifact']['path']))==row['generated_owner_artifact']
for unit in out['units']:
 assert artifact(pathlib.Path(unit['generated_unit']['path']))==unit['generated_unit']
 assert sha((B/'staged'/unit['original_unit']['relative_path']).read_bytes())==unit['verified_actual_source_sha256']
assert artifact(obs)==out['observer_generated'] and artifact(jp)==out['observer_source']
assert artifact(B/'translation/batch-manifest.tsv')==out['batch_manifest']
for name,expected in parity_artifacts.items():assert artifact(P/name)==expected
for probe in custom.values():
 for current in (probe['source'],probe['receipt'],probe['generated'],*probe['observer_artifacts'].values()):
  assert artifact(pathlib.Path(current['path']))==current
for rel,digest in R['generated_evidence']['files'].items():assert artifact(root/rel)['sha256']==digest
out['producer_verified_before_and_after']=True
with Q.open('x') as stream:stream.write(json.dumps(out,indent=2)+'\n')
print('FINAL',Q,sha(Q.read_bytes()),len(Q.read_bytes()))
print('explicit adapters',sum(bool(r['explicit_adapter_witnesses']) for r in ledger))
