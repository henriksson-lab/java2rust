//! Opt-in real Commons CLI milestone: selected production callback bodies only.
//! Recipe: JAVA2RUST_COMMONS_CLI_SOURCE=<untouched 1.9.0 checkout> JAVA_HOME=<JDK19>
//! RUST_MIN_STACK=8388608 cargo test --lib actual_commons_cli_public_option_constructors_and_validator_callbacks_match_original_jdk -- --ignored --exact
//! Add the module-qualified test name when invoking a standalone libtest host.
use crate::{
    java_ir::{Member, Modifier},
    jvm_component,
    jvm_source_scaffold::{self as scaffold, CallbackKind, JavacRequest, SourceUnit},
    original_java_authority::{
        OriginalDeclarationId, OriginalEncoding, OriginalJavaTypeSelection as TypeGraph,
        OriginalTypeSelectionInput, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    },
    source_input::SourceEncoding,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
const COMMIT: &str = "698b238276c0e22e97e4aec703a0b00201d29666";
const PIN_ROWS_SHA: &str = "9387a9189fe43bbacb538b0c626b7b1c68c09ec94ec0409dca3f138da5594fa1";
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn hash(path: &Path) -> String {
    digest(&std::fs::read(path).unwrap())
}
fn run(work: &Path, label: &str, command: &mut Command) -> Output {
    let output = command.output().unwrap();
    std::fs::write(work.join(format!("{label}.stdout")), &output.stdout).unwrap();
    std::fs::write(work.join(format!("{label}.stderr")), &output.stderr).unwrap();
    std::fs::write(
        work.join(format!("{label}.command")),
        format!("{command:?}\n"),
    )
    .unwrap();
    assert!(
        output.status.success(),
        "{label}: {command:?}\n{}\n{}\nartifacts: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
        work.display()
    );
    output
}
fn clean_java(command: &mut Command) -> &mut Command {
    for name in [
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
        "CLASSPATH",
    ] {
        command.env_remove(name);
    }
    command
}
fn pin_rows(pin: &Path, work: &Path, epoch: &str) -> BTreeMap<String, String> {
    let head = run(
        work,
        &format!("{epoch}-git-head"),
        Command::new("git")
            .arg("-C")
            .arg(pin)
            .args(["rev-parse", "HEAD"]),
    );
    assert_eq!(String::from_utf8(head.stdout).unwrap().trim(), COMMIT);
    let status = run(
        work,
        &format!("{epoch}-git-status"),
        Command::new("git")
            .arg("-C")
            .arg(pin)
            .args(["status", "--porcelain"]),
    );
    assert!(
        status.stdout.is_empty(),
        "corpus checkout must remain untouched"
    );
    let files = run(
        work,
        &format!("{epoch}-git-files"),
        Command::new("git")
            .arg("-C")
            .arg(pin)
            .args(["ls-files", "-z"]),
    );
    let rows = files
        .stdout
        .split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .map(|name| {
            let name = std::str::from_utf8(name).unwrap().to_string();
            let value = hash(&pin.join(&name));
            (name, value)
        })
        .collect::<BTreeMap<_, _>>();
    assert_eq!(rows.len(), 116);
    assert_eq!(digest(&serde_json::to_vec(&rows).unwrap()), PIN_ROWS_SHA);
    rows
}
fn descriptor(graph: &TypeGraph) -> String {
    match graph {
        TypeGraph::Declared { binary_name, .. } => format!("L{};", binary_name.replace('.', "/")),
        TypeGraph::Array(element) => format!("[{}", descriptor(element)),
        TypeGraph::Primitive(name) => match name.as_str() {
            "boolean" => "Z",
            "byte" => "B",
            "short" => "S",
            "char" => "C",
            "int" => "I",
            "long" => "J",
            "float" => "F",
            "double" => "D",
            _ => panic!("unproved primitive"),
        }
        .into(),
        TypeGraph::Void => "V".into(),
        _ => panic!("selected CLI declaration requires missing exact erasure receipt"),
    }
}
fn flags(modifiers: &[Modifier]) -> u16 {
    let mut result = 0;
    for (modifier, bit) in [
        (Modifier::Public, 1),
        (Modifier::Private, 2),
        (Modifier::Protected, 4),
        (Modifier::Static, 8),
        (Modifier::Final, 16),
        (Modifier::Native, 256),
        (Modifier::Abstract, 1024),
    ] {
        if modifiers.contains(&modifier) {
            result |= bit;
        }
    }
    result
}
fn compilation_error(work: &Path, stage: &str, error: String) -> ! {
    std::fs::write(work.join(format!("{stage}-ERROR.txt")), &error).unwrap();
    panic!("{stage}: {error}\nartifacts: {}", work.display())
}
const ORACLE: &str = r#"package org.apache.commons.cli;
public class CallbackOracle {
 static String hex(String s){if(s==null)return "-";String digits="0123456789abcdef";StringBuilder b=new StringBuilder();for(int i=0;i<s.length();i++){int c=s.charAt(i);for(int shift=12;shift>=0;shift-=4)b.append(digits.charAt((c>>shift)&15));}return b.toString();}
 static String ch(char c){return hex(String.valueOf(c));}
 static final String DESC="desc\ud800",LONG="long\udfff";
 static void emit(String tag,int mode,String input,boolean arg){
  String prefix="case|"+tag+"|"+mode+"|"+hex(input)+"|";
  try{
   Option o=mode==0?new Option(input,arg,DESC):mode==1?new Option(input,DESC):new Option(input,LONG,arg,DESC);
   Class<?> type=(Class<?>)o.getType();
   System.out.println(prefix+"ok|"+hex(o.getOpt())+"|"+hex(o.getLongOpt())+"|"+hex(o.getDescription())+"|"+o.getArgs()+"|"+hex(o.getArgName())+"|"+hex(type.getName())+"|"+ch(o.getValueSeparator())+"|"+o.hasArg()+":"+o.hasArgs()+":"+o.hasLongOpt()+":"+o.hasOptionalArg()+":"+o.isRequired()+"|"+(o.getOpt()==input)+":"+(o.getLongOpt()==(mode==2?LONG:null))+":"+(o.getDescription()==DESC)+":"+(type==String.class));
  }catch(Throwable e){System.out.println(prefix+"err|"+hex(e.getClass().getName())+"|"+hex(e.getMessage()));}
 }
 static void built(String tag,Option o){
  Class<?> type=(Class<?>)o.getType();
  System.out.println("builder-"+tag+"|"+hex(o.getOpt())+"|"+hex(o.getLongOpt())+"|"+hex(o.getDescription())+"|"+o.getArgs()+"|"+hex(o.getArgName())+"|"+hex(o.getSince())+"|"+hex(type.getName())+"|"+ch(o.getValueSeparator())+"|"+o.hasOptionalArg()+":"+o.isRequired()+"|"+(o.getDeprecated()==null)+"|"+o.getValuesList().size());
 }
 static void builders(){
  String input=new String("builder"),arg="arg\udfff",since="v\ud800",nextDesc="next\udfff",nextLong="next\ud800";
  Option.Builder b=Option.builder(input);Option initial=b.build();built("default",initial);
  built("long",Option.builder(null).longOpt(LONG).build());
  try{Option.builder(null).build();throw new AssertionError("missing builder error");}
  catch(IllegalArgumentException e){System.out.println("builder-error|"+hex(e.getClass().getName())+"|"+hex(e.getMessage()));}
  boolean[] fluent={b.argName(arg)==b,b.desc(DESC)==b,b.longOpt(LONG)==b,b.numberOfArgs(2)==b,b.optionalArg(true)==b,b.required(true)==b,b.since(since)==b,b.valueSeparator('\udfff')==b,b.type(null)==b};
  System.out.print("builder-fluent|");for(int i=0;i<fluent.length;i++){if(i>0)System.out.print(':');System.out.print(fluent[i]);}System.out.println();
  Option configured=b.build();built("configured",configured);
  b.desc(nextDesc).longOpt(nextLong).numberOfArgs(4).required(false);
  Option mutated=b.build();built("mutated",mutated);built("snapshot",configured);
  System.out.println("builder-identity|"+(initial!=configured)+":"+(configured!=mutated)+":"+(configured.getOpt()==input)+":"+(mutated.getOpt()==input)+":"+(configured.getDescription()==DESC)+":"+(mutated.getDescription()==nextDesc)+":"+(configured.getLongOpt()==LONG)+":"+(mutated.getLongOpt()==nextLong)+":"+(configured.getArgName()==arg)+":"+(configured.getSince()==since)+":"+(initial.getValuesList()!=configured.getValuesList())+":"+(configured.getValuesList()!=mutated.getValuesList()));
  b.type(Integer.class);Option typed=b.build();built("typed",typed);
  b.type(null);Option reset=b.build();built("reset-type",reset);
  System.out.println("builder-types|"+(initial.getType()==String.class)+":"+(typed.getType()==Integer.class)+":"+(reset.getType()==String.class));
 }
 static Option stateOption(String name,int count,char separator){return Option.builder(name).numberOfArgs(count).valueSeparator(separator).build();}
 static void state(String tag,Option option,java.util.List<String> alias){
  java.util.List<String> values=option.getValuesList();StringBuilder tokens=new StringBuilder();
  for(int i=0;i<values.size();i++){if(i>0)tokens.append(',');tokens.append(hex(values.get(i)));}
  System.out.println("values-"+tag+"|"+option.getArgs()+"|"+option.hasValueSeparator()+"|"+values.size()+"|"+tokens+"|"+(values==alias));
 }
 static void process(String tag,Option option,String input){
  try{option.processValue(input);System.out.println("process-"+tag+"|ok");}
  catch(Throwable error){System.out.println("process-"+tag+"|err|"+hex(error.getClass().getName())+"|"+(error instanceof IllegalArgumentException?hex(error.getMessage()):"-"));}
 }
 static void stateful(){
  Option finite=stateOption("finite",2,'=');java.util.List<String> finiteList=finite.getValuesList();
  process("finite",finite,"a=b=c");state("finite",finite,finiteList);
  process("full",finite,"extra");state("full-unchanged",finite,finiteList);
  finite.clearValues();state("finite-cleared",finite,finiteList);
  String whole=new String("whole\ud800");process("finite-refill",finite,whole);state("finite-refill",finite,finiteList);
  System.out.println("value-identity|finite|"+(finite.getValuesList().get(0)==whole));
  Option single=stateOption("single",1,'=');java.util.List<String> singleList=single.getValuesList();String unsplit=new String("one=two");
  process("single",single,unsplit);state("single",single,singleList);
  System.out.println("value-identity|single|"+(single.getValuesList().get(0)==unsplit));
  Option unlimited=stateOption("unlimited",Option.UNLIMITED_VALUES,'=');java.util.List<String> unlimitedList=unlimited.getValuesList();
  process("unlimited",unlimited,"=a==\ud800=");state("unlimited",unlimited,unlimitedList);
  unlimited.clearValues();state("unlimited-cleared",unlimited,unlimitedList);
  String tail=new String("tail");process("unlimited-refill",unlimited,tail);state("unlimited-refill",unlimited,unlimitedList);
  System.out.println("value-identity|unlimited|"+(unlimited.getValuesList().get(0)==tail));
  Option none=stateOption("none",Option.UNINITIALIZED,'\0');java.util.List<String> noneList=none.getValuesList();
  process("noargs",none,"blocked");state("noargs-unchanged",none,noneList);
  Option plain=stateOption("plain",2,'\0');java.util.List<String> plainList=plain.getValuesList();String raw=new String("a=b\udfff");
  process("plain",plain,raw);state("plain",plain,plainList);
  process("plain-null",plain,null);state("plain-null",plain,plainList);
  System.out.println("value-identity|plain|"+(plain.getValuesList().get(0)==raw)+":"+(plain.getValuesList().get(1)==null)+":"+(plainList!=finiteList));
  Option nullSeparator=stateOption("nullseparator",2,'=');java.util.List<String> nullList=nullSeparator.getValuesList();
  process("separator-null",nullSeparator,null);state("separator-null-unchanged",nullSeparator,nullList);
 }
 static void matching(String tag,Options options,java.util.Map map,String query,String[] stored){
  try{
   java.util.List<String> matches=options.getMatchingOptions(query);StringBuilder text=new StringBuilder(),aliases=new StringBuilder(),queries=new StringBuilder();
   for(int i=0;i<matches.size();i++){if(i>0){text.append(',');aliases.append(':');queries.append(':');}String value=matches.get(i);text.append(hex(value));boolean owned=false;for(String key:stored)owned|=key==value;aliases.append(owned);queries.append(value==query);}
   int size=matches.size(),mapSize=map.size();String mutable;
   try{matches.add("observer-added");mutable="yes";}catch(UnsupportedOperationException error){mutable=error.getClass().getName();}
   System.out.println("matching-"+tag+"|"+size+"|"+text+"|"+aliases+"|"+queries+"|"+mutable+"|"+(map.size()==mapSize));
  }catch(Throwable error){System.out.println("matching-"+tag+"|err|"+error.getClass().getName());}
 }
 @SuppressWarnings({"rawtypes","unchecked"})
 static void matchingCases()throws Exception{
  Options options=new Options();java.lang.reflect.Field field=Options.class.getDeclaredField("longOpts");field.setAccessible(true);java.util.Map map=(java.util.Map)field.get(options);
  String a=new String("alpha"),ab=new String("alphabet"),b=new String("beta"),high=new String(new char[]{'s','\ud800','x'}),low=new String(new char[]{'\udfff','z'});String[] stored={a,ab,b,high,low};
  for(String key:stored)map.put(key,null);
  matching("exact",options,map,new String("alpha"),stored);
  matching("prefix",options,map,new String("alp"),stored);
  matching("one-hyphen",options,map,new String("-alpha"),stored);
  matching("two-hyphens",options,map,new String("--alpha"),stored);
  matching("hyphen-prefix",options,map,new String("--alp"),stored);
  matching("empty-prefix",options,map,new String("--"),stored);
  matching("surrogate",options,map,new String(new char[]{'s','\ud800'}),stored);
  matching("missing",options,map,new String("absent"),stored);
  matching("null-live",options,map,null,stored);
  map.put(Integer.valueOf(7),null);
  matching("dirty-exact",options,map,new String("alpha"),stored);
  matching("dirty-prefix",options,map,new String("absent"),stored);
  map.clear();map.put(null,null);String[] nullStored={null};
  matching("null-key-exact",options,map,null,nullStored);
  matching("null-key-body",options,map,new String("absent"),nullStored);
  map.clear();matching("empty-null",options,map,null,new String[0]);
 }
 @SuppressWarnings("unchecked") static java.util.Map<Object,Object> rawField(Object object,String name)throws Exception{java.lang.reflect.Field f=object.getClass().getDeclaredField(name);f.setAccessible(true);return(java.util.Map<Object,Object>)f.get(object);}
 static Option groupOption(String opt,String longOpt){return Option.builder(opt).longOpt(longOpt).required(true).build();}
 static boolean ordered(java.util.Collection<?> values,Object...expected){Object[] actual=values.toArray();if(actual.length!=expected.length)return false;for(int i=0;i<actual.length;i++)if(actual[i]!=expected[i])return false;return true;}
 static String addGroup(Options options,OptionGroup group){try{return options.addOptionGroup(group)==options?"same":"wrong";}catch(Throwable error){return error.getClass().getName();}}
 static void groupCases()throws Exception{
  Options options=new Options();OptionGroup group=new OptionGroup();group.setRequired(true);Option a=groupOption("ga","long-a"),b=groupOption(null,"long\ud800");
  java.util.Map<Object,Object> seed=rawField(group,"optionMap"),shorts=rawField(options,"shortOpts"),longs=rawField(options,"longOpts"),groups=rawField(options,"optionGroups");
  java.lang.reflect.Field requiredField=Options.class.getDeclaredField("requiredOpts");requiredField.setAccessible(true);java.util.List<?> required=(java.util.List<?>)requiredField.get(options);
  seed.put("unrelated1",a);seed.put("unrelated2",b);java.util.Collection<Option> live=group.getOptions();
  System.out.println("group-required|"+addGroup(options,group)+"|"+group.isRequired()+":"+a.isRequired()+":"+b.isRequired()+"|"+(shorts.get("ga")==a)+":"+(shorts.get("long\ud800")==b)+":"+(longs.get("long-a")==a)+":"+(longs.get("long\ud800")==b)+":"+(groups.get("ga")==group)+":"+(groups.get("long\ud800")==group)+"|"+ordered(required,group));
  System.out.println("group-repeat|"+addGroup(options,group)+"|"+ordered(required,group,group)+"|"+shorts.size()+":"+groups.size());
  java.util.Collection<OptionGroup> gs=options.getOptionGroups(),gs2=options.getOptionGroups();java.util.Collection<Option> os=options.getOptions(),os2=options.getOptions();java.util.List<Option> hs=options.helpOptions(),hs2=options.helpOptions();
  String readonly;try{os.add(a);readonly="bad";}catch(UnsupportedOperationException error){readonly=error.getClass().getName();}
  System.out.println("group-copies|"+gs.size()+":"+gs.contains(group)+":"+(gs!=gs2)+"|"+ordered(os,a,b)+":"+(os!=os2)+"|"+ordered(hs,a,b)+":"+(hs!=hs2)+"|"+readonly);
  hs.add(a);System.out.println("group-copy-mutable|"+ordered(hs,a,b,a)+"|"+shorts.size());
  Option c=groupOption("gc",null);seed.put("third",c);System.out.println("group-live-view|"+ordered(live,a,b,c)+"|"+shorts.size()+"|"+ordered(os,a,b));
  System.out.println("group-live-add|"+addGroup(options,group)+"|"+c.isRequired()+"|"+ordered(required,group,group,group)+"|"+ordered(options.getOptions(),a,b,c));
  OptionGroup later=new OptionGroup();Option d=groupOption("gd",null);rawField(later,"optionMap").put("different",d);String laterResult=addGroup(options,later);
  java.util.Collection<OptionGroup> current=options.getOptionGroups();System.out.println("group-snapshots|"+laterResult+"|"+gs.size()+":"+gs.contains(group)+":"+gs.contains(later)+"|"+current.size()+":"+current.contains(group)+":"+current.contains(later)+"|"+ordered(os,a,b)+":"+ordered(options.getOptions(),a,b,c,d)+":"+ordered(hs,a,b,a));
  System.out.println("group-header-aliases|"+(shorts==rawField(options,"shortOpts"))+":"+(longs==rawField(options,"longOpts"))+":"+(groups==rawField(options,"optionGroups"))+":"+(required==requiredField.get(options))+":"+(seed==rawField(group,"optionMap")));
  Options repeated=new Options();OptionGroup repeat=new OptionGroup();Option e=groupOption("ge",null);java.util.Map<Object,Object> repeatSeed=rawField(repeat,"optionMap");repeatSeed.put("one",e);repeatSeed.put("two",e);System.out.println("group-duplicate|"+addGroup(repeated,repeat)+"|"+e.isRequired()+"|"+ordered(repeated.getOptions(),e)+"|"+repeated.getOptionGroups().size());
  for(boolean req:new boolean[]{true,false}){Options empty=new Options();OptionGroup eg=new OptionGroup();eg.setRequired(req);String result=addGroup(empty,eg);System.out.println("group-empty-"+req+"|"+result+"|"+((java.util.List<?>)requiredField.get(empty)).size()+":"+empty.getOptions().size());}
  Options nullTarget=new Options();System.out.println("group-null|"+addGroup(nullTarget,null)+"|"+nullTarget.getOptions().size()+":"+((java.util.List<?>)requiredField.get(nullTarget)).size());
  for(boolean dirty:new boolean[]{false,true}){Options partial=new Options();OptionGroup bad=new OptionGroup();bad.setRequired(true);Option first=groupOption("gp",null);java.util.Map<Object,Object> badSeed=rawField(bad,"optionMap");badSeed.put("first",first);badSeed.put("second",dirty?Integer.valueOf(7):null);String result=addGroup(partial,bad);System.out.println("group-partial-"+dirty+"|"+result+"|"+first.isRequired()+"|"+ordered(partial.getOptions(),first)+"|"+ordered((java.util.List<?>)requiredField.get(partial),bad)+"|"+(rawField(partial,"optionGroups").get("gp")==bad));}
 }
 static void requiredCases()throws Exception{
  Options options=new Options();Option first=groupOption(new String("rk"),"old-long"),other=groupOption(new String("sk"),null),replacement=groupOption(new String("rk"),"new-long");
  java.lang.reflect.Field f=Options.class.getDeclaredField("requiredOpts");f.setAccessible(true);java.util.List<?> required=(java.util.List<?>)f.get(options);java.util.Map<Object,Object> shorts=rawField(options,"shortOpts"),longs=rawField(options,"longOpts");
  boolean same=options.addOption(first)==options;System.out.println("required-add-first|"+same+"|"+first.isRequired()+"|"+required.size()+":"+ordered(required,first.getKey())+"|"+(shorts.get("rk")==first)+":"+(longs.get("old-long")==first));
  same=options.addOption(other)==options;System.out.println("required-add-other|"+same+"|"+first.isRequired()+":"+other.isRequired()+"|"+required.size()+":"+ordered(required,first.getKey(),other.getKey())+"|"+(shorts.get("rk")==first)+":"+(shorts.get("sk")==other));
  same=options.addOption(replacement)==options;System.out.println("required-add-replace|"+same+"|"+first.isRequired()+":"+other.isRequired()+":"+replacement.isRequired()+"|"+required.size()+":"+ordered(required,other.getKey(),replacement.getKey())+"|"+(shorts.get("rk")==replacement)+":"+(shorts.get("sk")==other)+":"+(longs.get("old-long")==first)+":"+(longs.get("new-long")==replacement)+"|"+(first.getKey()!=replacement.getKey()));
 }
 @SuppressWarnings({"rawtypes","unchecked"})
 static void ambiguousCases(){
  String option=new String(new char[]{'a','l','\udfff'});
  java.util.List<String> matches=new java.util.ArrayList<>();matches.add(new String("alpha"));matches.add(new String(new char[]{'a','\ud800'}));matches.add(new String("beta"));
  AmbiguousOptionException error=new AmbiguousOptionException(option,matches);String message=error.getMessage();
  System.out.println("ambiguous-order|"+hex(message)+"|"+(error.getOption()==option)+":"+(error.getMatchingOptions()==matches));
  matches.add("later");System.out.println("ambiguous-mutate|"+error.getMatchingOptions().size()+"|"+(error.getMessage()==message)+"|"+hex(error.getMessage()));
  java.util.List<String> empty=new java.util.ArrayList<>();
  System.out.println("ambiguous-empty|"+hex(new AmbiguousOptionException(option,empty).getMessage()));
  AmbiguousOptionException nullOption=new AmbiguousOptionException(null,empty);System.out.println("ambiguous-null-option|"+hex(nullOption.getMessage())+"|"+(nullOption.getOption()==null)+":"+(nullOption.getMatchingOptions()==empty));
  try{new AmbiguousOptionException(option,null);throw new AssertionError();}catch(NullPointerException expected){System.out.println("ambiguous-null-matches|err|"+expected.getClass().getName());}
  java.util.List dirty=new java.util.ArrayList();dirty.add(Integer.valueOf(7));
  try{new AmbiguousOptionException(option,dirty);throw new AssertionError();}catch(ClassCastException expected){System.out.println("ambiguous-dirty|err|"+expected.getClass().getName());}
  java.util.List<String> nulls=new java.util.ArrayList<>();nulls.add(null);nulls.add("x");System.out.println("ambiguous-null-element|"+hex(new AmbiguousOptionException(option,nulls).getMessage()));
 }
 static void exceptionCases()throws Exception{
  Option first=new Option(new String("one"),DESC),second=new Option(new String("two"),DESC);OptionGroup group=new OptionGroup();java.util.Map seed=rawField(group,"optionMap");seed.put(first.getKey(),first);seed.put(second.getKey(),second);
  group.setSelected(first);group.setSelected(first);
  try{group.setSelected(second);throw new AssertionError();}catch(AlreadySelectedException error){System.out.println("already-selected|"+hex(error.getMessage())+"|"+(error.getOptionGroup()==group)+":"+(error.getOption()==second)+":"+(group.getSelected()==first.getKey()));}
  group.setSelected(null);boolean reset=group.getSelected()==null;group.setSelected(second);System.out.println("already-reset|"+reset+":"+(group.getSelected()==second.getKey()));
  String detail=new String(new char[]{'d','\ud800'});AlreadySelectedException direct=new AlreadySelectedException(detail);System.out.println("already-message|"+hex(direct.getMessage())+"|"+(direct.getMessage()==detail)+":"+(direct.getOption()==null)+":"+(direct.getOptionGroup()==null));
  try{new AlreadySelectedException(null,second);throw new AssertionError();}catch(NullPointerException expected){System.out.println("already-null-group|err|"+expected.getClass().getName());}
  try{new AlreadySelectedException(group,null);throw new AssertionError();}catch(NullPointerException expected){System.out.println("already-null-option|err|"+expected.getClass().getName());}
  java.util.List one=new java.util.ArrayList();one.add(new String(new char[]{'r','\ud800'}));MissingOptionException single=new MissingOptionException(one);System.out.println("missing-one|"+hex(single.getMessage())+"|"+(single.getMissingOptions()==one));
  java.util.List mixed=new java.util.ArrayList();mixed.add("key");mixed.add(Integer.valueOf(7));mixed.add(null);mixed.add(group);MissingOptionException error=new MissingOptionException(mixed);String message=error.getMessage();System.out.println("missing-mixed|"+hex(message)+"|"+(error.getMissingOptions()==mixed));
  mixed.add("later");System.out.println("missing-mutate|"+error.getMissingOptions().size()+"|"+(error.getMessage()==message)+"|"+hex(error.getMessage()));
  try{new MissingOptionException((java.util.List)null);throw new AssertionError();}catch(NullPointerException expected){System.out.println("missing-null-list|err|"+expected.getClass().getName());}
  MissingOptionException supplied=new MissingOptionException(detail);System.out.println("missing-message|"+hex(supplied.getMessage())+"|"+(supplied.getMessage()==detail)+":"+(supplied.getMissingOptions()==null));
  System.out.println("missing-empty|"+hex(new MissingOptionException(new java.util.ArrayList()).getMessage()));
 }
 public static void main(String[] args)throws Exception{
  String[] inputs={null,"","?","@","-","a","7","a-b","a.b","\ud800","a\u0301","\u0301"};
  for(int i=0;i<inputs.length;i++)for(int mode=0;mode<3;mode++)emit("base"+i,mode,inputs[i],i%2==0);
  char[] opts=OptionValidator.ADDITIONAL_OPTION_CHARS,longs=OptionValidator.ADDITIONAL_LONG_CHARS;
  System.out.println("arrays|"+(opts==OptionValidator.ADDITIONAL_OPTION_CHARS)+":"+(longs==OptionValidator.ADDITIONAL_LONG_CHARS));
  opts[0]='!';longs[0]='.';
  emit("mutated0",0,"!",false);emit("mutated1",1,"?",false);emit("mutated2",2,"a.",true);emit("mutated3",0,"a-",false);
  opts[0]='?';longs[0]='-';emit("restored0",0,"!",false);emit("restored1",2,"a-",true);
  Option separator=new Option("sep",DESC);separator.setValueSeparator('=');System.out.println("separator|"+ch(separator.getValueSeparator()));separator.setValueSeparator('\udfff');System.out.println("separator|"+ch(separator.getValueSeparator()));
  builders();
  stateful();
  matchingCases();
  groupCases();
  requiredCases();
  ambiguousCases();
  exceptionCases();
 }
}
"#;
const CALLER: &str = r#"
include!("component.rs");
mod probe_local {
use super::with_selected_jvm_callbacks;
use java2rust_jvm::{JavaArgument as A,JavaRef,JavaClass,Method,Constructor,Jvm,Error};
fn u(s:&str)->Vec<u16>{s.encode_utf16().collect()}
fn hex(units:&[u16])->String{use std::fmt::Write;let mut out=String::new();for unit in units{write!(out,"{unit:04x}").unwrap();}out}
fn encoded<'a>(vm:&'a Jvm,value:Option<&JavaRef<'a>>)->java2rust_jvm::Result<'a,String>{match value{Some(value)=>Ok(hex(&vm.string_units(value)?)),None=>Ok("-".into())}}
struct Methods<'a>{strings:Vec<Method<'a>>,args:Method<'a>,sep:Method<'a>,bools:Vec<Method<'a>>,type_:Method<'a>,class_name:Method<'a>,string_class:JavaClass<'a>}
fn method<'a>(vm:&'a Jvm,class:&JavaClass<'a>,name:&str,desc:&str)->java2rust_jvm::Result<'a,Method<'a>>{vm.declared_method(class,&u(name),&u(desc))}
fn emit<'a>(vm:&'a Jvm,ctors:&[Constructor<'a>],m:&Methods<'a>,desc:&JavaRef<'a>,long:&JavaRef<'a>,tag:&str,mode:usize,input:Option<Vec<u16>>,arg:bool)->java2rust_jvm::Result<'a,()>{
 let prefix=format!("case|{tag}|{mode}|{}|",input.as_ref().map_or_else(||"-".into(),|v|hex(v)));
 let input=input.as_ref().map(|units|vm.new_string(units)).transpose()?;
 let arguments=match mode{0=>vec![A::Reference(input.as_ref()),A::Boolean(arg),A::Reference(Some(desc))],1=>vec![A::Reference(input.as_ref()),A::Reference(Some(desc))],2=>vec![A::Reference(input.as_ref()),A::Reference(Some(long)),A::Boolean(arg),A::Reference(Some(desc))],_=>panic!("mode")};
 let result=ctors[mode].begin_birth().and_then(|birth|birth.finish(&arguments));
 match result{
  Ok(object)=>{
   let mut refs=Vec::new();for getter in &m.strings{refs.push(getter.invoke_virtual(Some(&object),&[])?.into_reference()?);}
   let type_=m.type_.invoke_virtual(Some(&object),&[])?.into_reference()?.expect("actual Class field");
   let type_name=m.class_name.invoke_virtual(Some(&type_),&[])?.into_reference()?.expect("Class name");
   let count=m.args.invoke_virtual(Some(&object),&[])?.into_int()?;let separator=m.sep.invoke_virtual(Some(&object),&[])?.into_char()?;
   let mut bools=Vec::new();for getter in &m.bools{bools.push(getter.invoke_virtual(Some(&object),&[])?.into_boolean()?);}
   println!("{}ok|{}|{}|{}|{}|{}|{}|{:04x}|{}:{}:{}:{}:{}|{}:{}:{}:{}",prefix,encoded(vm,refs[0].as_ref())?,encoded(vm,refs[1].as_ref())?,encoded(vm,refs[2].as_ref())?,count,encoded(vm,refs[3].as_ref())?,encoded(vm,Some(&type_name))?,separator,bools[0],bools[1],bools[2],bools[3],bools[4],vm.same(refs[0].as_ref(),input.as_ref())?,vm.same(refs[1].as_ref(),if mode==2{Some(long)}else{None})?,vm.same(refs[2].as_ref(),Some(desc))?,vm.same(Some(&type_),Some(m.string_class.as_reference()))?);
  },
  Err(Error::Java(error))=>{let class=vm.class_name(&vm.class_of(&error)?)?;let message=vm.throwable_message(&error)?;println!("{}err|{}|{}",prefix,hex(&class),encoded(vm,message.as_ref())?);},
  Err(host)=>return Err(host),
 }Ok(())
}
fn getter_ref<'a>(vm:&'a Jvm,class:&JavaClass<'a>,object:&JavaRef<'a>,name:&str,desc:&str)->java2rust_jvm::Result<'a,Option<JavaRef<'a>>>{method(vm,class,name,desc)?.invoke_virtual(Some(object),&[])?.into_reference()}
fn built<'a>(vm:&'a Jvm,class:&JavaClass<'a>,m:&Methods<'a>,tag:&str,object:&JavaRef<'a>)->java2rust_jvm::Result<'a,()>{
 let mut refs=Vec::new();for name in ["getOpt","getLongOpt","getDescription","getArgName","getSince"]{refs.push(getter_ref(vm,class,object,name,"()Ljava/lang/String;")?);}
 let type_=m.type_.invoke_virtual(Some(object),&[])?.into_reference()?.expect("actual Class");
 let type_name=m.class_name.invoke_virtual(Some(&type_),&[])?.into_reference()?.expect("Class name");
 let args=m.args.invoke_virtual(Some(object),&[])?.into_int()?;let separator=m.sep.invoke_virtual(Some(object),&[])?.into_char()?;
 let optional=m.bools[3].invoke_virtual(Some(object),&[])?.into_boolean()?;let required=m.bools[4].invoke_virtual(Some(object),&[])?.into_boolean()?;
 let deprecated=getter_ref(vm,class,object,"getDeprecated","()Lorg/apache/commons/cli/DeprecatedAttributes;")?;
 let values=getter_ref(vm,class,object,"getValuesList","()Ljava/util/List;")?.expect("real values list");
 let array_list=vm.load_class(&u("java.util.ArrayList"),false)?;
 let size=method(vm,&array_list,"size","()I")?.invoke_virtual(Some(&values),&[])?.into_int()?;
 println!("builder-{tag}|{}|{}|{}|{}|{}|{}|{}|{:04x}|{}:{}|{}|{}",encoded(vm,refs[0].as_ref())?,encoded(vm,refs[1].as_ref())?,encoded(vm,refs[2].as_ref())?,args,encoded(vm,refs[3].as_ref())?,encoded(vm,refs[4].as_ref())?,encoded(vm,Some(&type_name))?,separator,optional,required,deprecated.is_none(),size);Ok(())
}
fn builders<'a>(vm:&'a Jvm,class:&JavaClass<'a>,m:&Methods<'a>,desc:&JavaRef<'a>,long:&JavaRef<'a>)->java2rust_jvm::Result<'a,()>{
 let factory=method(vm,class,"builder","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;")?;
 let input=vm.new_string(&u("builder"))?;let arg=vm.new_string(&[97,114,103,0xdfff])?;let since=vm.new_string(&[118,0xd800])?;
 let next_desc=vm.new_string(&[110,101,120,116,0xdfff])?;let next_long=vm.new_string(&[110,101,120,116,0xd800])?;
 let b=factory.invoke_static(&[A::Reference(Some(&input))])?.into_reference()?.expect("Builder");
 let builder_class=vm.class_of(&b)?;let build=method(vm,&builder_class,"build","()Lorg/apache/commons/cli/Option;")?;
 let initial=build.invoke_virtual(Some(&b),&[])?.into_reference()?.expect("Option");built(vm,class,m,"default",&initial)?;
 let long_builder=factory.invoke_static(&[A::Reference(None)])?.into_reference()?.expect("Builder");
 let set_long=method(vm,&builder_class,"longOpt","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;")?;
 let long_result=set_long.invoke_virtual(Some(&long_builder),&[A::Reference(Some(long))])?.into_reference()?.expect("fluent Builder");assert!(vm.same(Some(&long_result),Some(&long_builder))?);
 let long_option=build.invoke_virtual(Some(&long_builder),&[])?.into_reference()?.expect("Option");built(vm,class,m,"long",&long_option)?;
 let invalid=factory.invoke_static(&[A::Reference(None)])?.into_reference()?.expect("Builder");
 match build.invoke_virtual(Some(&invalid),&[]){Err(Error::Java(error))=>{let name=vm.class_name(&vm.class_of(&error)?)?;let message=vm.throwable_message(&error)?;println!("builder-error|{}|{}",hex(&name),encoded(vm,message.as_ref())?);},Err(host)=>return Err(host),Ok(_)=>panic!("missing builder error")}
 let mut fluent=Vec::new();
 for (name,descriptor,argument) in [
  ("argName","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",A::Reference(Some(&arg))),
  ("desc","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",A::Reference(Some(desc))),
  ("longOpt","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",A::Reference(Some(long))),
  ("numberOfArgs","(I)Lorg/apache/commons/cli/Option$Builder;",A::Int(2)),
  ("optionalArg","(Z)Lorg/apache/commons/cli/Option$Builder;",A::Boolean(true)),
  ("required","(Z)Lorg/apache/commons/cli/Option$Builder;",A::Boolean(true)),
  ("since","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",A::Reference(Some(&since))),
  ("valueSeparator","(C)Lorg/apache/commons/cli/Option$Builder;",A::Char(0xdfff)),
  ("type","(Ljava/lang/Class;)Lorg/apache/commons/cli/Option$Builder;",A::Reference(None)),
 ]{let returned=method(vm,&builder_class,name,descriptor)?.invoke_virtual(Some(&b),&[argument])?.into_reference()?.expect("fluent Builder");fluent.push(vm.same(Some(&returned),Some(&b))?);}
 println!("builder-fluent|{}",fluent.iter().map(|v|v.to_string()).collect::<Vec<_>>().join(":"));
 let configured=build.invoke_virtual(Some(&b),&[])?.into_reference()?.expect("Option");built(vm,class,m,"configured",&configured)?;
 for (name,descriptor,argument) in [
  ("desc","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",A::Reference(Some(&next_desc))),
  ("longOpt","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",A::Reference(Some(&next_long))),
  ("numberOfArgs","(I)Lorg/apache/commons/cli/Option$Builder;",A::Int(4)),
  ("required","(Z)Lorg/apache/commons/cli/Option$Builder;",A::Boolean(false)),
 ]{let returned=method(vm,&builder_class,name,descriptor)?.invoke_virtual(Some(&b),&[argument])?.into_reference()?.expect("fluent Builder");assert!(vm.same(Some(&returned),Some(&b))?);}
 let mutated=build.invoke_virtual(Some(&b),&[])?.into_reference()?.expect("Option");built(vm,class,m,"mutated",&mutated)?;built(vm,class,m,"snapshot",&configured)?;
 let get=|object:&JavaRef<'a>,name:&str|getter_ref(vm,class,object,name,"()Ljava/lang/String;");
 let initial_values=getter_ref(vm,class,&initial,"getValuesList","()Ljava/util/List;")?;let configured_values=getter_ref(vm,class,&configured,"getValuesList","()Ljava/util/List;")?;let mutated_values=getter_ref(vm,class,&mutated,"getValuesList","()Ljava/util/List;")?;
 let identities=[!vm.same(Some(&initial),Some(&configured))?,!vm.same(Some(&configured),Some(&mutated))?,vm.same(get(&configured,"getOpt")?.as_ref(),Some(&input))?,vm.same(get(&mutated,"getOpt")?.as_ref(),Some(&input))?,vm.same(get(&configured,"getDescription")?.as_ref(),Some(desc))?,vm.same(get(&mutated,"getDescription")?.as_ref(),Some(&next_desc))?,vm.same(get(&configured,"getLongOpt")?.as_ref(),Some(long))?,vm.same(get(&mutated,"getLongOpt")?.as_ref(),Some(&next_long))?,vm.same(get(&configured,"getArgName")?.as_ref(),Some(&arg))?,vm.same(get(&configured,"getSince")?.as_ref(),Some(&since))?,!vm.same(initial_values.as_ref(),configured_values.as_ref())?,!vm.same(configured_values.as_ref(),mutated_values.as_ref())?];
 println!("builder-identity|{}",identities.iter().map(|v|v.to_string()).collect::<Vec<_>>().join(":"));
 let type_setter=method(vm,&builder_class,"type","(Ljava/lang/Class;)Lorg/apache/commons/cli/Option$Builder;")?;let integer=vm.load_class(&u("java.lang.Integer"),false)?;
 type_setter.invoke_virtual(Some(&b),&[A::Reference(Some(integer.as_reference()))])?.into_reference()?;
 let typed=build.invoke_virtual(Some(&b),&[])?.into_reference()?.expect("Option");built(vm,class,m,"typed",&typed)?;
 type_setter.invoke_virtual(Some(&b),&[A::Reference(None)])?.into_reference()?;
 let reset=build.invoke_virtual(Some(&b),&[])?.into_reference()?.expect("Option");built(vm,class,m,"reset-type",&reset)?;
 let initial_type=m.type_.invoke_virtual(Some(&initial),&[])?.into_reference()?;let typed_type=m.type_.invoke_virtual(Some(&typed),&[])?.into_reference()?;let reset_type=m.type_.invoke_virtual(Some(&reset),&[])?.into_reference()?;
 println!("builder-types|{}:{}:{}",vm.same(initial_type.as_ref(),Some(m.string_class.as_reference()))?,vm.same(typed_type.as_ref(),Some(integer.as_reference()))?,vm.same(reset_type.as_ref(),Some(m.string_class.as_reference()))?);Ok(())
}
fn values<'a>(vm:&'a Jvm,class:&JavaClass<'a>,option:&JavaRef<'a>)->java2rust_jvm::Result<'a,JavaRef<'a>>{Ok(getter_ref(vm,class,option,"getValuesList","()Ljava/util/List;")?.expect("actual values list"))}
fn observed_value<'a>(vm:&'a Jvm,list:&JavaRef<'a>,index:i32)->java2rust_jvm::Result<'a,Option<JavaRef<'a>>>{let array_list=vm.load_class(&u("java.util.ArrayList"),false)?;method(vm,&array_list,"get","(I)Ljava/lang/Object;")?.invoke_virtual(Some(list),&[A::Int(index)])?.into_reference()}
fn state<'a>(vm:&'a Jvm,class:&JavaClass<'a>,tag:&str,option:&JavaRef<'a>,alias:&JavaRef<'a>)->java2rust_jvm::Result<'a,()>{
 let list=values(vm,class,option)?;let array_list=vm.load_class(&u("java.util.ArrayList"),false)?;
 let size=method(vm,&array_list,"size","()I")?.invoke_virtual(Some(&list),&[])?.into_int()?;let mut tokens=Vec::new();
 for index in 0..size{tokens.push(encoded(vm,observed_value(vm,&list,index)?.as_ref())?);}
 let args=method(vm,class,"getArgs","()I")?.invoke_virtual(Some(option),&[])?.into_int()?;
 let separator=method(vm,class,"hasValueSeparator","()Z")?.invoke_virtual(Some(option),&[])?.into_boolean()?;
 println!("values-{tag}|{args}|{separator}|{size}|{}|{}",tokens.join(","),vm.same(Some(&list),Some(alias))?);Ok(())
}
fn process<'a>(vm:&'a Jvm,class:&JavaClass<'a>,tag:&str,option:&JavaRef<'a>,input:Option<&JavaRef<'a>>)->java2rust_jvm::Result<'a,()>{
 match method(vm,class,"processValue","(Ljava/lang/String;)V")?.invoke_virtual(Some(option),&[A::Reference(input)]){
  Ok(value)=>{value.into_void()?;println!("process-{tag}|ok");},
  Err(Error::Java(error))=>{let name=vm.class_name(&vm.class_of(&error)?)?;let message=if name==u("java.lang.IllegalArgumentException"){encoded(vm,vm.throwable_message(&error)?.as_ref())?}else{"-".into()};println!("process-{tag}|err|{}|{message}",hex(&name));},
  Err(host)=>return Err(host),
 }Ok(())
}
fn state_option<'a>(vm:&'a Jvm,class:&JavaClass<'a>,name:&str,count:i32,separator:u16)->java2rust_jvm::Result<'a,JavaRef<'a>>{
 let name=vm.new_string(&u(name))?;let b=method(vm,class,"builder","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;")?.invoke_static(&[A::Reference(Some(&name))])?.into_reference()?.expect("Builder");let builder_class=vm.class_of(&b)?;
 method(vm,&builder_class,"numberOfArgs","(I)Lorg/apache/commons/cli/Option$Builder;")?.invoke_virtual(Some(&b),&[A::Int(count)])?.into_reference()?;
 method(vm,&builder_class,"valueSeparator","(C)Lorg/apache/commons/cli/Option$Builder;")?.invoke_virtual(Some(&b),&[A::Char(separator)])?.into_reference()?;
 Ok(method(vm,&builder_class,"build","()Lorg/apache/commons/cli/Option;")?.invoke_virtual(Some(&b),&[])?.into_reference()?.expect("Option"))
}
fn clear<'a>(vm:&'a Jvm,class:&JavaClass<'a>,option:&JavaRef<'a>)->java2rust_jvm::Result<'a,()>{method(vm,class,"clearValues","()V")?.invoke_virtual(Some(option),&[])?.into_void()}
fn stateful<'a>(vm:&'a Jvm,class:&JavaClass<'a>)->java2rust_jvm::Result<'a,()>{
 let finite=state_option(vm,class,"finite",2,61)?;let finite_list=values(vm,class,&finite)?;
 process(vm,class,"finite",&finite,Some(&vm.new_string(&u("a=b=c"))?))?;state(vm,class,"finite",&finite,&finite_list)?;
 process(vm,class,"full",&finite,Some(&vm.new_string(&u("extra"))?))?;state(vm,class,"full-unchanged",&finite,&finite_list)?;
 clear(vm,class,&finite)?;state(vm,class,"finite-cleared",&finite,&finite_list)?;
 let whole=vm.new_string(&[119,104,111,108,101,0xd800])?;process(vm,class,"finite-refill",&finite,Some(&whole))?;state(vm,class,"finite-refill",&finite,&finite_list)?;
 println!("value-identity|finite|{}",vm.same(observed_value(vm,&finite_list,0)?.as_ref(),Some(&whole))?);
 let single=state_option(vm,class,"single",1,61)?;let single_list=values(vm,class,&single)?;let unsplit=vm.new_string(&u("one=two"))?;
 process(vm,class,"single",&single,Some(&unsplit))?;state(vm,class,"single",&single,&single_list)?;println!("value-identity|single|{}",vm.same(observed_value(vm,&single_list,0)?.as_ref(),Some(&unsplit))?);
 let unlimited=state_option(vm,class,"unlimited",-2,61)?;let unlimited_list=values(vm,class,&unlimited)?;
 process(vm,class,"unlimited",&unlimited,Some(&vm.new_string(&[61,97,61,61,0xd800,61])?))?;state(vm,class,"unlimited",&unlimited,&unlimited_list)?;
 clear(vm,class,&unlimited)?;state(vm,class,"unlimited-cleared",&unlimited,&unlimited_list)?;
 let tail=vm.new_string(&u("tail"))?;process(vm,class,"unlimited-refill",&unlimited,Some(&tail))?;state(vm,class,"unlimited-refill",&unlimited,&unlimited_list)?;
 println!("value-identity|unlimited|{}",vm.same(observed_value(vm,&unlimited_list,0)?.as_ref(),Some(&tail))?);
 let none=state_option(vm,class,"none",-1,0)?;let none_list=values(vm,class,&none)?;process(vm,class,"noargs",&none,Some(&vm.new_string(&u("blocked"))?))?;state(vm,class,"noargs-unchanged",&none,&none_list)?;
 let plain=state_option(vm,class,"plain",2,0)?;let plain_list=values(vm,class,&plain)?;let raw=vm.new_string(&[97,61,98,0xdfff])?;
 process(vm,class,"plain",&plain,Some(&raw))?;state(vm,class,"plain",&plain,&plain_list)?;process(vm,class,"plain-null",&plain,None)?;state(vm,class,"plain-null",&plain,&plain_list)?;
 println!("value-identity|plain|{}:{}:{}",vm.same(observed_value(vm,&plain_list,0)?.as_ref(),Some(&raw))?,observed_value(vm,&plain_list,1)?.is_none(),!vm.same(Some(&plain_list),Some(&finite_list))?);
 let null_separator=state_option(vm,class,"nullseparator",2,61)?;let null_list=values(vm,class,&null_separator)?;process(vm,class,"separator-null",&null_separator,None)?;state(vm,class,"separator-null-unchanged",&null_separator,&null_list)?;Ok(())
}
fn matching<'a>(vm:&'a Jvm,class:&JavaClass<'a>,options:&JavaRef<'a>,map:&JavaRef<'a>,list_class:&JavaClass<'a>,tag:&str,query:Option<&JavaRef<'a>>,stored:&[Option<&JavaRef<'a>>])->java2rust_jvm::Result<'a,()>{
 let invoked=method(vm,class,"getMatchingOptions","(Ljava/lang/String;)Ljava/util/List;")?.invoke_virtual(Some(options),&[A::Reference(query)]);
 let matches=match invoked{Ok(value)=>value.into_reference()?.expect("list"),Err(Error::Java(error))=>{println!("matching-{tag}|err|{}",String::from_utf16(&vm.class_name(&vm.class_of(&error)?)?).unwrap());return Ok(());},Err(error)=>return Err(error)};
 let size=method(vm,list_class,"size","()I")?.prepare_public_interface()?.invoke_interface(Some(&matches),&[])?.into_int()?;
 let get=method(vm,list_class,"get","(I)Ljava/lang/Object;")?.prepare_public_interface()?;
 let mut text=Vec::new();let mut aliases=Vec::new();let mut queries=Vec::new();
 for i in 0..size{let value=get.invoke_interface(Some(&matches),&[A::Int(i)])?.into_reference()?;text.push(encoded(vm,value.as_ref())?);let mut owned=false;for key in stored{owned|=vm.same(*key,value.as_ref())?;}aliases.push(owned.to_string());queries.push(vm.same(value.as_ref(),query)?.to_string());}
 let map_class=vm.load_class(&u("java.util.Map"),false)?;
 let map_size=method(vm,&map_class,"size","()I")?.prepare_public_interface()?;let before=map_size.invoke_interface(Some(map),&[])?.into_int()?;
 let marker=vm.new_string(&u("observer-added"))?;
 let mutable=match method(vm,list_class,"add","(Ljava/lang/Object;)Z")?.prepare_public_interface()?.invoke_interface(Some(&matches),&[A::Reference(Some(&marker))]){Ok(value)=>{value.into_boolean()?;"yes".to_owned()},Err(Error::Java(error))=>String::from_utf16(&vm.class_name(&vm.class_of(&error)?)?).unwrap(),Err(error)=>return Err(error)};
 let after=map_size.invoke_interface(Some(map),&[])?.into_int()?;
 println!("matching-{tag}|{size}|{}|{}|{}|{mutable}|{}",text.join(","),aliases.join(":"),queries.join(":"),before==after);Ok(())
}
fn matching_cases<'a>(vm:&'a Jvm,class:&JavaClass<'a>)->java2rust_jvm::Result<'a,()>{
 let options=vm.declared_constructor(class,&u("()V"))?.begin_birth()?.finish(&[])?;
 let field=vm.declared_field(class,&u("longOpts"),&u("Ljava/util/Map;"))?;assert!(!field.is_static()&&field.is_final());let map=field.get_reference(Some(&options))?.expect("live longOpts");
 let map_class=vm.load_class(&u("java.util.Map"),false)?;let put=method(vm,&map_class,"put","(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;")?.prepare_public_interface()?;let clear=method(vm,&map_class,"clear","()V")?.prepare_public_interface()?;
 let list_class=vm.load_class(&u("java.util.List"),false)?;
 let a=vm.new_string(&u("alpha"))?;let ab=vm.new_string(&u("alphabet"))?;let b=vm.new_string(&u("beta"))?;let high=vm.new_string(&[115,0xd800,120])?;let low=vm.new_string(&[0xdfff,122])?;
 let stored=[Some(&a),Some(&ab),Some(&b),Some(&high),Some(&low)];for key in stored{put.invoke_interface(Some(&map),&[A::Reference(key),A::Reference(None)])?.into_reference()?;}
 for (tag,units) in [("exact",u("alpha")),("prefix",u("alp")),("one-hyphen",u("-alpha")),("two-hyphens",u("--alpha")),("hyphen-prefix",u("--alp")),("empty-prefix",u("--")),("surrogate",vec![115,0xd800]),("missing",u("absent"))]{let query=vm.new_string(&units)?;matching(vm,class,&options,&map,&list_class,tag,Some(&query),&stored)?;}
 matching(vm,class,&options,&map,&list_class,"null-live",None,&stored)?;
 let integer=vm.load_class(&u("java.lang.Integer"),false)?;let dirty=method(vm,&integer,"valueOf","(I)Ljava/lang/Integer;")?.invoke_static(&[A::Int(7)])?.into_reference()?.unwrap();put.invoke_interface(Some(&map),&[A::Reference(Some(&dirty)),A::Reference(None)])?.into_reference()?;
 for(tag,value)in[("dirty-exact","alpha"),("dirty-prefix","absent")]{let query=vm.new_string(&u(value))?;matching(vm,class,&options,&map,&list_class,tag,Some(&query),&stored)?;}
 clear.invoke_interface(Some(&map),&[])?.into_void()?;put.invoke_interface(Some(&map),&[A::Reference(None),A::Reference(None)])?.into_reference()?;
 matching(vm,class,&options,&map,&list_class,"null-key-exact",None,&[None])?;let query=vm.new_string(&u("absent"))?;matching(vm,class,&options,&map,&list_class,"null-key-body",Some(&query),&[None])?;
 clear.invoke_interface(Some(&map),&[])?.into_void()?;matching(vm,class,&options,&map,&list_class,"empty-null",None,&[])?;Ok(())
}
fn raw_map<'a>(vm:&'a Jvm,class:&JavaClass<'a>,object:&JavaRef<'a>,name:&str)->java2rust_jvm::Result<'a,JavaRef<'a>>{Ok(vm.declared_field(class,&u(name),&u("Ljava/util/Map;"))?.get_reference(Some(object))?.expect("actual map"))}
fn interface<'a>(vm:&'a Jvm,owner:&str,name:&str,desc:&str)->java2rust_jvm::Result<'a,Method<'a>>{method(vm,&vm.load_class(&u(owner),false)?,name,desc)?.prepare_public_interface()}
fn collection_size<'a>(vm:&'a Jvm,object:&JavaRef<'a>)->java2rust_jvm::Result<'a,i32>{interface(vm,"java.util.Collection","size","()I")?.invoke_interface(Some(object),&[])?.into_int()}
fn collection_has<'a>(vm:&'a Jvm,object:&JavaRef<'a>,value:&JavaRef<'a>)->java2rust_jvm::Result<'a,bool>{interface(vm,"java.util.Collection","contains","(Ljava/lang/Object;)Z")?.invoke_interface(Some(object),&[A::Reference(Some(value))])?.into_boolean()}
fn ordered<'a>(vm:&'a Jvm,object:&JavaRef<'a>,expected:&[&JavaRef<'a>])->java2rust_jvm::Result<'a,bool>{let array=interface(vm,"java.util.Collection","toArray","()[Ljava/lang/Object;")?.invoke_interface(Some(object),&[])?.into_reference()?.expect("observer array");if vm.array_length(Some(&array))?!=expected.len() as i32{return Ok(false)}for(i,value)in expected.iter().enumerate(){if !vm.same(vm.object_array_get(Some(&array),i as i32)?.as_ref(),Some(value))?{return Ok(false)}}Ok(true)}
fn group_option<'a>(vm:&'a Jvm,class:&JavaClass<'a>,opt:Option<&str>,long:Option<&[u16]>)->java2rust_jvm::Result<'a,JavaRef<'a>>{let opt=opt.map(|s|vm.new_string(&u(s))).transpose()?;let long=long.map(|s|vm.new_string(s)).transpose()?;let b=method(vm,class,"builder","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;")?.invoke_static(&[A::Reference(opt.as_ref())])?.into_reference()?.expect("builder");let bc=vm.class_of(&b)?;method(vm,&bc,"longOpt","(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;")?.invoke_virtual(Some(&b),&[A::Reference(long.as_ref())])?.into_reference()?;method(vm,&bc,"required","(Z)Lorg/apache/commons/cli/Option$Builder;")?.invoke_virtual(Some(&b),&[A::Boolean(true)])?.into_reference()?;Ok(method(vm,&bc,"build","()Lorg/apache/commons/cli/Option;")?.invoke_virtual(Some(&b),&[])?.into_reference()?.expect("option"))}
fn add_group<'a>(vm:&'a Jvm,class:&JavaClass<'a>,options:&JavaRef<'a>,group:Option<&JavaRef<'a>>)->java2rust_jvm::Result<'a,String>{match method(vm,class,"addOptionGroup","(Lorg/apache/commons/cli/OptionGroup;)Lorg/apache/commons/cli/Options;")?.invoke_virtual(Some(options),&[A::Reference(group)]){Ok(v)=>Ok(if vm.same(v.into_reference()?.as_ref(),Some(options))?{"same"}else{"wrong"}.into()),Err(Error::Java(e))=>Ok(String::from_utf16(&vm.class_name(&vm.class_of(&e)?)?).unwrap()),Err(e)=>Err(e)}}
fn group_cases<'a>(vm:&'a Jvm,oc:&JavaClass<'a>,gc:&JavaClass<'a>,option:&JavaClass<'a>)->java2rust_jvm::Result<'a,()>{
 let oc_new=vm.declared_constructor(oc,&u("()V"))?;let gc_new=vm.declared_constructor(gc,&u("()V"))?;let options=oc_new.begin_birth()?.finish(&[])?;let group=gc_new.begin_birth()?.finish(&[])?;let set=method(vm,gc,"setRequired","(Z)V")?;set.invoke_virtual(Some(&group),&[A::Boolean(true)])?.into_void()?;
 let a=group_option(vm,option,Some("ga"),Some(&u("long-a")))?;let b=group_option(vm,option,None,Some(&[108,111,110,103,0xd800]))?;let seed=raw_map(vm,gc,&group,"optionMap")?;let shorts=raw_map(vm,oc,&options,"shortOpts")?;let longs=raw_map(vm,oc,&options,"longOpts")?;let groups=raw_map(vm,oc,&options,"optionGroups")?;let rf=vm.declared_field(oc,&u("requiredOpts"),&u("Ljava/util/List;"))?;let required=rf.get_reference(Some(&options))?.expect("required");
 let put=interface(vm,"java.util.Map","put","(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;")?;let get=interface(vm,"java.util.Map","get","(Ljava/lang/Object;)Ljava/lang/Object;")?;let size=interface(vm,"java.util.Map","size","()I")?;
 for(k,v)in[("unrelated1",&a),("unrelated2",&b)]{put.invoke_interface(Some(&seed),&[A::Reference(Some(&vm.new_string(&u(k))?)),A::Reference(Some(v))])?.into_reference()?;}let live=getter_ref(vm,gc,&group,"getOptions","()Ljava/util/Collection;")?.unwrap();
 let result=add_group(vm,oc,&options,Some(&group))?;let req=method(vm,option,"isRequired","()Z")?;let mut aliases=Vec::new();for(map,key,value)in[(&shorts,u("ga"),&a),(&shorts,vec![108,111,110,103,0xd800],&b),(&longs,u("long-a"),&a),(&longs,vec![108,111,110,103,0xd800],&b),(&groups,u("ga"),&group),(&groups,vec![108,111,110,103,0xd800],&group)]{aliases.push(vm.same(get.invoke_interface(Some(map),&[A::Reference(Some(&vm.new_string(&key)?))])?.into_reference()?.as_ref(),Some(value))?.to_string());}
 println!("group-required|{result}|{}:{}:{}|{}|{}",method(vm,gc,"isRequired","()Z")?.invoke_virtual(Some(&group),&[])?.into_boolean()?,req.invoke_virtual(Some(&a),&[])?.into_boolean()?,req.invoke_virtual(Some(&b),&[])?.into_boolean()?,aliases.join(":"),ordered(vm,&required,&[&group])?);
 let result=add_group(vm,oc,&options,Some(&group))?;println!("group-repeat|{result}|{}|{}:{}",ordered(vm,&required,&[&group,&group])?,size.invoke_interface(Some(&shorts),&[])?.into_int()?,size.invoke_interface(Some(&groups),&[])?.into_int()?);
 let option_groups=method(vm,oc,"getOptionGroups","()Ljava/util/Collection;")?;let option_values=method(vm,oc,"getOptions","()Ljava/util/Collection;")?;let help=method(vm,oc,"helpOptions","()Ljava/util/List;")?;
 let gs=option_groups.invoke_virtual(Some(&options),&[])?.into_reference()?.unwrap();let gs2=option_groups.invoke_virtual(Some(&options),&[])?.into_reference()?.unwrap();let os=option_values.invoke_virtual(Some(&options),&[])?.into_reference()?.unwrap();let os2=option_values.invoke_virtual(Some(&options),&[])?.into_reference()?.unwrap();let hs=help.invoke_virtual(Some(&options),&[])?.into_reference()?.unwrap();let hs2=help.invoke_virtual(Some(&options),&[])?.into_reference()?.unwrap();let add=interface(vm,"java.util.Collection","add","(Ljava/lang/Object;)Z")?;
 let readonly=match add.invoke_interface(Some(&os),&[A::Reference(Some(&a))]){Ok(_)=>"bad".into(),Err(Error::Java(e))=>String::from_utf16(&vm.class_name(&vm.class_of(&e)?)?).unwrap(),Err(e)=>return Err(e)};
 println!("group-copies|{}:{}:{}|{}:{}|{}:{}|{readonly}",collection_size(vm,&gs)?,collection_has(vm,&gs,&group)?,!vm.same(Some(&gs),Some(&gs2))?,ordered(vm,&os,&[&a,&b])?,!vm.same(Some(&os),Some(&os2))?,ordered(vm,&hs,&[&a,&b])?,!vm.same(Some(&hs),Some(&hs2))?);
 add.invoke_interface(Some(&hs),&[A::Reference(Some(&a))])?.into_boolean()?;println!("group-copy-mutable|{}|{}",ordered(vm,&hs,&[&a,&b,&a])?,size.invoke_interface(Some(&shorts),&[])?.into_int()?);
 let c=group_option(vm,option,Some("gc"),None)?;put.invoke_interface(Some(&seed),&[A::Reference(Some(&vm.new_string(&u("third"))?)),A::Reference(Some(&c))])?.into_reference()?;println!("group-live-view|{}|{}|{}",ordered(vm,&live,&[&a,&b,&c])?,size.invoke_interface(Some(&shorts),&[])?.into_int()?,ordered(vm,&os,&[&a,&b])?);
 let result=add_group(vm,oc,&options,Some(&group))?;println!("group-live-add|{result}|{}|{}|{}",req.invoke_virtual(Some(&c),&[])?.into_boolean()?,ordered(vm,&required,&[&group,&group,&group])?,ordered(vm,option_values.invoke_virtual(Some(&options),&[])?.into_reference()?.as_ref().unwrap(),&[&a,&b,&c])?);
 let later=gc_new.begin_birth()?.finish(&[])?;let d=group_option(vm,option,Some("gd"),None)?;put.invoke_interface(Some(&raw_map(vm,gc,&later,"optionMap")?),&[A::Reference(Some(&vm.new_string(&u("different"))?)),A::Reference(Some(&d))])?.into_reference()?;let result=add_group(vm,oc,&options,Some(&later))?;let current=option_groups.invoke_virtual(Some(&options),&[])?.into_reference()?.unwrap();
 println!("group-snapshots|{result}|{}:{}:{}|{}:{}:{}|{}:{}:{}",collection_size(vm,&gs)?,collection_has(vm,&gs,&group)?,collection_has(vm,&gs,&later)?,collection_size(vm,&current)?,collection_has(vm,&current,&group)?,collection_has(vm,&current,&later)?,ordered(vm,&os,&[&a,&b])?,ordered(vm,option_values.invoke_virtual(Some(&options),&[])?.into_reference()?.as_ref().unwrap(),&[&a,&b,&c,&d])?,ordered(vm,&hs,&[&a,&b,&a])?);
 println!("group-header-aliases|{}:{}:{}:{}:{}",vm.same(Some(&shorts),Some(&raw_map(vm,oc,&options,"shortOpts")?))?,vm.same(Some(&longs),Some(&raw_map(vm,oc,&options,"longOpts")?))?,vm.same(Some(&groups),Some(&raw_map(vm,oc,&options,"optionGroups")?))?,vm.same(Some(&required),rf.get_reference(Some(&options))?.as_ref())?,vm.same(Some(&seed),Some(&raw_map(vm,gc,&group,"optionMap")?))?);
 let repeated=oc_new.begin_birth()?.finish(&[])?;let repeat=gc_new.begin_birth()?.finish(&[])?;let e=group_option(vm,option,Some("ge"),None)?;let repeat_seed=raw_map(vm,gc,&repeat,"optionMap")?;for key in ["one","two"]{put.invoke_interface(Some(&repeat_seed),&[A::Reference(Some(&vm.new_string(&u(key))?)),A::Reference(Some(&e))])?.into_reference()?;}let result=add_group(vm,oc,&repeated,Some(&repeat))?;println!("group-duplicate|{result}|{}|{}|{}",req.invoke_virtual(Some(&e),&[])?.into_boolean()?,ordered(vm,option_values.invoke_virtual(Some(&repeated),&[])?.into_reference()?.as_ref().unwrap(),&[&e])?,collection_size(vm,option_groups.invoke_virtual(Some(&repeated),&[])?.into_reference()?.as_ref().unwrap())?);
 for required_flag in [true,false]{let empty=oc_new.begin_birth()?.finish(&[])?;let eg=gc_new.begin_birth()?.finish(&[])?;set.invoke_virtual(Some(&eg),&[A::Boolean(required_flag)])?.into_void()?;let result=add_group(vm,oc,&empty,Some(&eg))?;println!("group-empty-{required_flag}|{result}|{}:{}",collection_size(vm,rf.get_reference(Some(&empty))?.as_ref().unwrap())?,collection_size(vm,option_values.invoke_virtual(Some(&empty),&[])?.into_reference()?.as_ref().unwrap())?);}
 let null_target=oc_new.begin_birth()?.finish(&[])?;let result=add_group(vm,oc,&null_target,None)?;println!("group-null|{result}|{}:{}",collection_size(vm,option_values.invoke_virtual(Some(&null_target),&[])?.into_reference()?.as_ref().unwrap())?,collection_size(vm,rf.get_reference(Some(&null_target))?.as_ref().unwrap())?);
 for dirty in [false,true]{let partial=oc_new.begin_birth()?.finish(&[])?;let bad=gc_new.begin_birth()?.finish(&[])?;set.invoke_virtual(Some(&bad),&[A::Boolean(true)])?.into_void()?;let first=group_option(vm,option,Some("gp"),None)?;let bad_seed=raw_map(vm,gc,&bad,"optionMap")?;put.invoke_interface(Some(&bad_seed),&[A::Reference(Some(&vm.new_string(&u("first"))?)),A::Reference(Some(&first))])?.into_reference()?;let pollution=if dirty{let ic=vm.load_class(&u("java.lang.Integer"),false)?;method(vm,&ic,"valueOf","(I)Ljava/lang/Integer;")?.invoke_static(&[A::Int(7)])?.into_reference()?}else{None};put.invoke_interface(Some(&bad_seed),&[A::Reference(Some(&vm.new_string(&u("second"))?)),A::Reference(pollution.as_ref())])?.into_reference()?;let result=add_group(vm,oc,&partial,Some(&bad))?;println!("group-partial-{dirty}|{result}|{}|{}|{}|{}",req.invoke_virtual(Some(&first),&[])?.into_boolean()?,ordered(vm,option_values.invoke_virtual(Some(&partial),&[])?.into_reference()?.as_ref().unwrap(),&[&first])?,ordered(vm,rf.get_reference(Some(&partial))?.as_ref().unwrap(),&[&bad])?,vm.same(get.invoke_interface(Some(&raw_map(vm,oc,&partial,"optionGroups")?),&[A::Reference(Some(&vm.new_string(&u("gp"))?))])?.into_reference()?.as_ref(),Some(&bad))?);}
 Ok(())
}
fn required_cases<'a>(vm:&'a Jvm,oc:&JavaClass<'a>,option:&JavaClass<'a>)->java2rust_jvm::Result<'a,()>{
 let options=vm.declared_constructor(oc,&u("()V"))?.begin_birth()?.finish(&[])?;let first=group_option(vm,option,Some("rk"),Some(&u("old-long")))?;let other=group_option(vm,option,Some("sk"),None)?;let replacement=group_option(vm,option,Some("rk"),Some(&u("new-long")))?;
 let required=vm.declared_field(oc,&u("requiredOpts"),&u("Ljava/util/List;"))?.get_reference(Some(&options))?.unwrap();let shorts=raw_map(vm,oc,&options,"shortOpts")?;let longs=raw_map(vm,oc,&options,"longOpts")?;let add=method(vm,oc,"addOption","(Lorg/apache/commons/cli/Option;)Lorg/apache/commons/cli/Options;")?;let req=method(vm,option,"isRequired","()Z")?;let key=method(vm,option,"getKey","()Ljava/lang/String;")?;let first_key=key.invoke_virtual(Some(&first),&[])?.into_reference()?.unwrap();let other_key=key.invoke_virtual(Some(&other),&[])?.into_reference()?.unwrap();let replacement_key=key.invoke_virtual(Some(&replacement),&[])?.into_reference()?.unwrap();let get=interface(vm,"java.util.Map","get","(Ljava/lang/Object;)Ljava/lang/Object;")?;
 let same=vm.same(add.invoke_virtual(Some(&options),&[A::Reference(Some(&first))])?.into_reference()?.as_ref(),Some(&options))?;let s=get.invoke_interface(Some(&shorts),&[A::Reference(Some(&first_key))])?.into_reference()?;let l=get.invoke_interface(Some(&longs),&[A::Reference(Some(&vm.new_string(&u("old-long"))?))])?.into_reference()?;println!("required-add-first|{same}|{}|{}:{}|{}:{}",req.invoke_virtual(Some(&first),&[])?.into_boolean()?,collection_size(vm,&required)?,ordered(vm,&required,&[&first_key])?,vm.same(s.as_ref(),Some(&first))?,vm.same(l.as_ref(),Some(&first))?);
 let same=vm.same(add.invoke_virtual(Some(&options),&[A::Reference(Some(&other))])?.into_reference()?.as_ref(),Some(&options))?;let s=get.invoke_interface(Some(&shorts),&[A::Reference(Some(&first_key))])?.into_reference()?;let t=get.invoke_interface(Some(&shorts),&[A::Reference(Some(&other_key))])?.into_reference()?;println!("required-add-other|{same}|{}:{}|{}:{}|{}:{}",req.invoke_virtual(Some(&first),&[])?.into_boolean()?,req.invoke_virtual(Some(&other),&[])?.into_boolean()?,collection_size(vm,&required)?,ordered(vm,&required,&[&first_key,&other_key])?,vm.same(s.as_ref(),Some(&first))?,vm.same(t.as_ref(),Some(&other))?);
 let same=vm.same(add.invoke_virtual(Some(&options),&[A::Reference(Some(&replacement))])?.into_reference()?.as_ref(),Some(&options))?;let mut aliases=Vec::new();for(map,k,value)in[(&shorts,&replacement_key,&replacement),(&shorts,&other_key,&other),(&longs,&vm.new_string(&u("old-long"))?,&first),(&longs,&vm.new_string(&u("new-long"))?,&replacement)]{aliases.push(vm.same(get.invoke_interface(Some(map),&[A::Reference(Some(k))])?.into_reference()?.as_ref(),Some(value))?.to_string());}println!("required-add-replace|{same}|{}:{}:{}|{}:{}|{}|{}",req.invoke_virtual(Some(&first),&[])?.into_boolean()?,req.invoke_virtual(Some(&other),&[])?.into_boolean()?,req.invoke_virtual(Some(&replacement),&[])?.into_boolean()?,collection_size(vm,&required)?,ordered(vm,&required,&[&other_key,&replacement_key])?,aliases.join(":"),!vm.same(Some(&first_key),Some(&replacement_key))?);Ok(())
}
fn observer_list<'a>(vm:&'a Jvm,values:&[Option<&JavaRef<'a>>])->java2rust_jvm::Result<'a,JavaRef<'a>>{
 let class=vm.load_class(&u("java.util.ArrayList"),false)?;let list=vm.declared_constructor(&class,&u("()V"))?.begin_birth()?.finish(&[])?;
 let add=method(vm,&class,"add","(Ljava/lang/Object;)Z")?;for value in values{add.invoke_virtual(Some(&list),&[A::Reference(*value)])?.into_boolean()?;}Ok(list)
}
fn ambiguous_cases<'a>(vm:&'a Jvm,class:&JavaClass<'a>,unrecognized:&JavaClass<'a>)->java2rust_jvm::Result<'a,()>{
 let ctor=vm.declared_constructor(class,&u("(Ljava/lang/String;Ljava/util/Collection;)V"))?;
 let matching=method(vm,class,"getMatchingOptions","()Ljava/util/Collection;")?;let option_getter=method(vm,unrecognized,"getOption","()Ljava/lang/String;")?;
 let throwable=vm.load_class(&u("java.lang.Throwable"),false)?;let get_message=method(vm,&throwable,"getMessage","()Ljava/lang/String;")?;
 let option=vm.new_string(&[97,108,0xdfff])?;let alpha=vm.new_string(&u("alpha"))?;let high=vm.new_string(&[97,0xd800])?;let beta=vm.new_string(&u("beta"))?;
 let matches=observer_list(vm,&[Some(&alpha),Some(&high),Some(&beta)])?;
 let error=ctor.begin_birth()?.finish(&[A::Reference(Some(&option)),A::Reference(Some(&matches))])?;
 let message=get_message.invoke_virtual(Some(&error),&[])?.into_reference()?;
 println!("ambiguous-order|{}|{}:{}",encoded(vm,message.as_ref())?,vm.same(option_getter.invoke_virtual(Some(&error),&[])?.into_reference()?.as_ref(),Some(&option))?,vm.same(matching.invoke_virtual(Some(&error),&[])?.into_reference()?.as_ref(),Some(&matches))?);
 let later=vm.new_string(&u("later"))?;interface(vm,"java.util.Collection","add","(Ljava/lang/Object;)Z")?.invoke_interface(Some(&matches),&[A::Reference(Some(&later))])?.into_boolean()?;
 let unchanged=get_message.invoke_virtual(Some(&error),&[])?.into_reference()?;
 let matching_alias=matching.invoke_virtual(Some(&error),&[])?.into_reference()?.expect("retained matches");
 println!("ambiguous-mutate|{}|{}|{}",collection_size(vm,&matching_alias)?,vm.same(unchanged.as_ref(),message.as_ref())?,encoded(vm,unchanged.as_ref())?);
 let empty=observer_list(vm,&[])?;let empty_error=ctor.begin_birth()?.finish(&[A::Reference(Some(&option)),A::Reference(Some(&empty))])?;
 println!("ambiguous-empty|{}",encoded(vm,get_message.invoke_virtual(Some(&empty_error),&[])?.into_reference()?.as_ref())?);
 let null_error=ctor.begin_birth()?.finish(&[A::Reference(None),A::Reference(Some(&empty))])?;
 println!("ambiguous-null-option|{}|{}:{}",encoded(vm,get_message.invoke_virtual(Some(&null_error),&[])?.into_reference()?.as_ref())?,option_getter.invoke_virtual(Some(&null_error),&[])?.into_reference()?.is_none(),vm.same(matching.invoke_virtual(Some(&null_error),&[])?.into_reference()?.as_ref(),Some(&empty))?);
 let integer=vm.load_class(&u("java.lang.Integer"),false)?;let wrong=method(vm,&integer,"valueOf","(I)Ljava/lang/Integer;")?.invoke_static(&[A::Int(7)])?.into_reference()?.unwrap();let dirty=observer_list(vm,&[Some(&wrong)])?;
 for(tag,values,expected)in[("null-matches",None,"java.lang.NullPointerException"),("dirty",Some(&dirty),"java.lang.ClassCastException")]{
  match ctor.begin_birth()?.finish(&[A::Reference(Some(&option)),A::Reference(values)]){Err(Error::Java(error))=>{let actual=vm.class_name(&vm.class_of(&error)?)?;assert_eq!(actual,u(expected));println!("ambiguous-{tag}|err|{}",String::from_utf16(&actual).unwrap());},Err(host)=>return Err(host),Ok(_)=>panic!("expected actual constructor error")}
 }
 let x=vm.new_string(&u("x"))?;let nulls=observer_list(vm,&[None,Some(&x)])?;let null_element=ctor.begin_birth()?.finish(&[A::Reference(Some(&option)),A::Reference(Some(&nulls))])?;
 println!("ambiguous-null-element|{}",encoded(vm,get_message.invoke_virtual(Some(&null_element),&[])?.into_reference()?.as_ref())?);Ok(())
}
fn exception_cases<'a>(vm:&'a Jvm,option:&JavaClass<'a>,group_class:&JavaClass<'a>,already:&JavaClass<'a>,missing:&JavaClass<'a>)->java2rust_jvm::Result<'a,()>{
 let option_ctor=vm.declared_constructor(option,&u("(Ljava/lang/String;Ljava/lang/String;)V"))?;let desc=vm.new_string(&[100,101,115,99,0xd800])?;let one=vm.new_string(&u("one"))?;let two=vm.new_string(&u("two"))?;
 let first=option_ctor.begin_birth()?.finish(&[A::Reference(Some(&one)),A::Reference(Some(&desc))])?;let second=option_ctor.begin_birth()?.finish(&[A::Reference(Some(&two)),A::Reference(Some(&desc))])?;
 let group=vm.declared_constructor(group_class,&u("()V"))?.begin_birth()?.finish(&[])?;let seed=raw_map(vm,group_class,&group,"optionMap")?;let put=interface(vm,"java.util.Map","put","(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;")?;
 let key=method(vm,option,"getKey","()Ljava/lang/String;")?;let first_key=key.invoke_virtual(Some(&first),&[])?.into_reference()?.unwrap();let second_key=key.invoke_virtual(Some(&second),&[])?.into_reference()?.unwrap();
 for(k,value)in[(&first_key,&first),(&second_key,&second)]{put.invoke_interface(Some(&seed),&[A::Reference(Some(k)),A::Reference(Some(value))])?.into_reference()?;}
 let selected=method(vm,group_class,"getSelected","()Ljava/lang/String;")?;let set=method(vm,group_class,"setSelected","(Lorg/apache/commons/cli/Option;)V")?;
 set.invoke_virtual(Some(&group),&[A::Reference(Some(&first))])?.into_void()?;set.invoke_virtual(Some(&group),&[A::Reference(Some(&first))])?.into_void()?;
 let throwable=vm.load_class(&u("java.lang.Throwable"),false)?;let message_getter=method(vm,&throwable,"getMessage","()Ljava/lang/String;")?;
 let get_option=method(vm,already,"getOption","()Lorg/apache/commons/cli/Option;")?;let get_group=method(vm,already,"getOptionGroup","()Lorg/apache/commons/cli/OptionGroup;")?;
 let thrown=match set.invoke_virtual(Some(&group),&[A::Reference(Some(&second))]){Err(Error::Java(error))=>error,Err(error)=>return Err(error),Ok(_)=>panic!("expected actualAlreadySelected")};assert_eq!(vm.class_name(&vm.class_of(&thrown)?)?,u("org.apache.commons.cli.AlreadySelectedException"));
 println!("already-selected|{}|{}:{}:{}",encoded(vm,message_getter.invoke_virtual(Some(&thrown),&[])?.into_reference()?.as_ref())?,vm.same(get_group.invoke_virtual(Some(&thrown),&[])?.into_reference()?.as_ref(),Some(&group))?,vm.same(get_option.invoke_virtual(Some(&thrown),&[])?.into_reference()?.as_ref(),Some(&second))?,vm.same(selected.invoke_virtual(Some(&group),&[])?.into_reference()?.as_ref(),Some(&first_key))?);
 set.invoke_virtual(Some(&group),&[A::Reference(None)])?.into_void()?;let reset=selected.invoke_virtual(Some(&group),&[])?.into_reference()?.is_none();set.invoke_virtual(Some(&group),&[A::Reference(Some(&second))])?.into_void()?;println!("already-reset|{reset}:{}",vm.same(selected.invoke_virtual(Some(&group),&[])?.into_reference()?.as_ref(),Some(&second_key))?);
 let detail=vm.new_string(&[100,0xd800])?;let direct=vm.declared_constructor(already,&u("(Ljava/lang/String;)V"))?.begin_birth()?.finish(&[A::Reference(Some(&detail))])?;let actual=message_getter.invoke_virtual(Some(&direct),&[])?.into_reference()?;
 println!("already-message|{}|{}:{}:{}",encoded(vm,actual.as_ref())?,vm.same(actual.as_ref(),Some(&detail))?,get_option.invoke_virtual(Some(&direct),&[])?.into_reference()?.is_none(),get_group.invoke_virtual(Some(&direct),&[])?.into_reference()?.is_none());
 let ctor=vm.declared_constructor(already,&u("(Lorg/apache/commons/cli/OptionGroup;Lorg/apache/commons/cli/Option;)V"))?;
 for(tag,g,o)in[("null-group",None,Some(&second)),("null-option",Some(&group),None)]{match ctor.begin_birth()?.finish(&[A::Reference(g),A::Reference(o)]){Err(Error::Java(error))=>{let actual=vm.class_name(&vm.class_of(&error)?)?;assert_eq!(actual,u("java.lang.NullPointerException"));println!("already-{tag}|err|{}",String::from_utf16(&actual).unwrap());},Err(error)=>return Err(error),Ok(_)=>panic!("expected originalctorNPE")}}
 let ctor=vm.declared_constructor(missing,&u("(Ljava/util/List;)V"))?;let get_missing=method(vm,missing,"getMissingOptions","()Ljava/util/List;")?;
 let r=vm.new_string(&[114,0xd800])?;let one=observer_list(vm,&[Some(&r)])?;let single=ctor.begin_birth()?.finish(&[A::Reference(Some(&one))])?;println!("missing-one|{}|{}",encoded(vm,message_getter.invoke_virtual(Some(&single),&[])?.into_reference()?.as_ref())?,vm.same(get_missing.invoke_virtual(Some(&single),&[])?.into_reference()?.as_ref(),Some(&one))?);
 let key=vm.new_string(&u("key"))?;let integer=vm.load_class(&u("java.lang.Integer"),false)?;let seven=method(vm,&integer,"valueOf","(I)Ljava/lang/Integer;")?.invoke_static(&[A::Int(7)])?.into_reference()?.unwrap();let mixed=observer_list(vm,&[Some(&key),Some(&seven),None,Some(&group)])?;
 let error=ctor.begin_birth()?.finish(&[A::Reference(Some(&mixed))])?;let message=message_getter.invoke_virtual(Some(&error),&[])?.into_reference()?;println!("missing-mixed|{}|{}",encoded(vm,message.as_ref())?,vm.same(get_missing.invoke_virtual(Some(&error),&[])?.into_reference()?.as_ref(),Some(&mixed))?);
 let later=vm.new_string(&u("later"))?;interface(vm,"java.util.Collection","add","(Ljava/lang/Object;)Z")?.invoke_interface(Some(&mixed),&[A::Reference(Some(&later))])?.into_boolean()?;let actual=message_getter.invoke_virtual(Some(&error),&[])?.into_reference()?;let view=get_missing.invoke_virtual(Some(&error),&[])?.into_reference()?.unwrap();println!("missing-mutate|{}|{}|{}",collection_size(vm,&view)?,vm.same(actual.as_ref(),message.as_ref())?,encoded(vm,actual.as_ref())?);
 match ctor.begin_birth()?.finish(&[A::Reference(None)]){Err(Error::Java(error))=>{let actual=vm.class_name(&vm.class_of(&error)?)?;assert_eq!(actual,u("java.lang.NullPointerException"));println!("missing-null-list|err|{}",String::from_utf16(&actual).unwrap());},Err(error)=>return Err(error),Ok(_)=>panic!("expected originalmissingNPE")}
 let supplied=vm.declared_constructor(missing,&u("(Ljava/lang/String;)V"))?.begin_birth()?.finish(&[A::Reference(Some(&detail))])?;let actual=message_getter.invoke_virtual(Some(&supplied),&[])?.into_reference()?;println!("missing-message|{}|{}:{}",encoded(vm,actual.as_ref())?,vm.same(actual.as_ref(),Some(&detail))?,get_missing.invoke_virtual(Some(&supplied),&[])?.into_reference()?.is_none());
 let empty=observer_list(vm,&[])?;let error=ctor.begin_birth()?.finish(&[A::Reference(Some(&empty))])?;println!("missing-empty|{}",encoded(vm,message_getter.invoke_virtual(Some(&error),&[])?.into_reference()?.as_ref())?);Ok(())
}
pub fn run(){let mut vm=Jvm::start("",true).unwrap();{let absent=vm.load_class(&u("org.apache.commons.cli.Option"),false);assert!(matches!(absent,Err(Error::Java(_))));}
 with_selected_jvm_callbacks(&vm,|context|{
  let option=context._definitions.classes.get("org.apache.commons.cli.Option").expect("exact SOURCE definition");let class=option.class();
  let mut ctors=Vec::new();for d in ["(Ljava/lang/String;ZLjava/lang/String;)V","(Ljava/lang/String;Ljava/lang/String;)V","(Ljava/lang/String;Ljava/lang/String;ZLjava/lang/String;)V"]{ctors.push(vm.declared_constructor(class,&u(d))?);}
  let mut strings=Vec::new();for name in ["getOpt","getLongOpt","getDescription","getArgName"]{strings.push(method(&vm,class,name,"()Ljava/lang/String;")?);}
  let mut bools=Vec::new();for name in ["hasArg","hasArgs","hasLongOpt","hasOptionalArg","isRequired"]{bools.push(method(&vm,class,name,"()Z")?);}
  let class_class=vm.load_class(&u("java.lang.Class"),false)?;
  let m=Methods{strings,args:method(&vm,class,"getArgs","()I")?,sep:method(&vm,class,"getValueSeparator","()C")?,bools,type_:method(&vm,class,"getType","()Ljava/lang/Object;")?,class_name:method(&vm,&class_class,"getName","()Ljava/lang/String;")?,string_class:vm.load_class(&u("java.lang.String"),false)?};
  let desc=vm.new_string(&[100,101,115,99,0xd800])?;let long=vm.new_string(&[108,111,110,103,0xdfff])?;
  let inputs=vec![None,Some(vec![]),Some(vec![63]),Some(vec![64]),Some(vec![45]),Some(vec![97]),Some(vec![55]),Some(vec![97,45,98]),Some(vec![97,46,98]),Some(vec![0xd800]),Some(vec![97,0x0301]),Some(vec![0x0301])];
  for (i,input) in inputs.iter().enumerate(){for mode in 0..3{emit(&vm,&ctors,&m,&desc,&long,&format!("base{i}"),mode,input.clone(),i%2==0)?;}}
  let validator=context._definitions.classes.get("org.apache.commons.cli.OptionValidator").expect("exact validator");let options=vm.declared_field(validator.class(),&u("ADDITIONAL_OPTION_CHARS"),&u("[C"))?;let longs=vm.declared_field(validator.class(),&u("ADDITIONAL_LONG_CHARS"),&u("[C"))?;assert!(options.is_static()&&options.is_final()&&longs.is_static()&&longs.is_final());
  let a=options.get_static()?.into_reference()?.expect("array");let b=longs.get_static()?.into_reference()?.expect("array");let a2=options.get_static()?.into_reference()?.unwrap();let b2=longs.get_static()?.into_reference()?.unwrap();println!("arrays|{}:{}",vm.same(Some(&a),Some(&a2))?,vm.same(Some(&b),Some(&b2))?);
  vm.char_array_set(Some(&a),0,33)?;vm.char_array_set(Some(&b),0,46)?;
  for (tag,mode,input,arg) in [("mutated0",0,vec![33],false),("mutated1",1,vec![63],false),("mutated2",2,vec![97,46],true),("mutated3",0,vec![97,45],false)]{emit(&vm,&ctors,&m,&desc,&long,tag,mode,Some(input),arg)?;}
  vm.char_array_set(Some(&a),0,63)?;vm.char_array_set(Some(&b),0,45)?;emit(&vm,&ctors,&m,&desc,&long,"restored0",0,Some(vec![33]),false)?;emit(&vm,&ctors,&m,&desc,&long,"restored1",2,Some(vec![97,45]),true)?;
  let sep=ctors[1].begin_birth()?.finish(&[A::Reference(Some(&vm.new_string(&u("sep"))?)),A::Reference(Some(&desc))])?;let setter=method(&vm,class,"setValueSeparator","(C)V")?;for value in [61u16,0xdfff]{setter.invoke_virtual(Some(&sep),&[A::Char(value)])?.into_void()?;println!("separator|{:04x}",m.sep.invoke_virtual(Some(&sep),&[])?.into_char()?);}
  builders(&vm,class,&m,&desc,&long)?;
  stateful(&vm,class)?;
  matching_cases(&vm,context._definitions.classes.get("org.apache.commons.cli.Options").expect("exact Options").class())?;
  group_cases(&vm,context._definitions.classes.get("org.apache.commons.cli.Options").unwrap().class(),context._definitions.classes.get("org.apache.commons.cli.OptionGroup").unwrap().class(),class)?;
  required_cases(&vm,context._definitions.classes.get("org.apache.commons.cli.Options").unwrap().class(),class)?;
  ambiguous_cases(&vm,context._definitions.classes.get("org.apache.commons.cli.AmbiguousOptionException").unwrap().class(),context._definitions.classes.get("org.apache.commons.cli.UnrecognizedOptionException").unwrap().class())?;
  exception_cases(&vm,class,context._definitions.classes.get("org.apache.commons.cli.OptionGroup").unwrap().class(),context._definitions.classes.get("org.apache.commons.cli.AlreadySelectedException").unwrap().class(),context._definitions.classes.get("org.apache.commons.cli.MissingOptionException").unwrap().class())?;
  Ok(())
 }).unwrap();vm.close().unwrap();}
}
fn main(){probe_local::run()}
"#;
#[test]
#[ignore = "explicit untouched Commons CLI1.9.0 checkout +JDK19; real production selected-callback parity"]
fn actual_commons_cli_public_option_constructors_and_validator_callbacks_match_original_jdk() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let pin = PathBuf::from(
        std::env::var_os("JAVA2RUST_COMMONS_CLI_SOURCE")
            .expect("set explicit untouched Commons CLI1.9.0 checkout"),
    )
    .canonicalize()
    .unwrap();
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"))
        .canonicalize()
        .unwrap();
    assert!(
        std::fs::read_to_string(jdk.join("release"))
            .unwrap()
            .contains("JAVA_VERSION=\"19"),
        "pinned JDK19 required"
    );
    let work = std::env::temp_dir().join(format!(
        "jvm-real-cli-callback-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    eprintln!("actual CLI selected callback artifacts: {}", work.display());
    let before = pin_rows(&pin, &work, "before");
    std::fs::write(
        work.join("PIN-BEFORE.json"),
        serde_json::to_vec_pretty(&before).unwrap(),
    )
    .unwrap();
    let sources = before
        .keys()
        .filter(|p| p.starts_with("src/main/java/") && p.ends_with(".java"))
        .map(|p| pin.join(p))
        .collect::<Vec<_>>();
    assert_eq!(sources.len(), 26);
    let runtime = root.join("runtime/java-jvm");
    let mut protected = vec![
        jdk.join("bin/java"),
        jdk.join("bin/javac"),
        jdk.join("lib/modules"),
        jdk.join("release"),
        jdk.join("lib/server/libjvm.so"),
    ];
    for p in [
        "Cargo.toml",
        "Cargo.lock",
        "build.rs",
        "native/bridge.c",
        "native/bridge.h",
        "src/lib.rs",
        "src/platform.rs",
        "src/platform_ffi.rs",
    ] {
        protected.push(runtime.join(p));
    }
    let tools_before = protected
        .iter()
        .map(|p| (p.clone(), hash(p)))
        .collect::<BTreeMap<_, _>>();
    std::fs::write(
        work.join("TOOLS-BEFORE.json"),
        serde_json::to_vec_pretty(&tools_before).unwrap(),
    )
    .unwrap();
    let oracle = work.join("oracle-source/org/apache/commons/cli/CallbackOracle.java");
    std::fs::create_dir_all(oracle.parent().unwrap()).unwrap();
    std::fs::write(&oracle, ORACLE).unwrap();
    let original_classes = work.join("original-classes");
    std::fs::create_dir(&original_classes).unwrap();
    run(
        &work,
        "original-javac",
        clean_java(&mut Command::new(jdk.join("bin/javac")))
            .args([
                "-J-Xss8m",
                "-proc:none",
                "-encoding",
                "UTF-8",
                "-classpath",
                "",
                "-sourcepath",
                "",
                "-d",
            ])
            .arg(&original_classes)
            .args(&sources)
            .arg(&oracle),
    );
    let baseline = run(
        &work,
        "original-java",
        clean_java(&mut Command::new(jdk.join("bin/java")))
            .arg("-Xss8m")
            .arg("-cp")
            .arg(&original_classes)
            .arg("org.apache.commons.cli.CallbackOracle"),
    );
    assert_eq!(
        String::from_utf8(baseline.stdout.clone())
            .unwrap()
            .lines()
            .count(),
        131
    );
    let prior120 = baseline
        .stdout
        .split_inclusive(|byte| *byte == b'\n')
        .take(120)
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(
        digest(&prior120),
        "fc5a81374074698bdc8477c412661e95511bc3035aecdfbb45fdf4e88ebcdefa",
        "prior120 rows remain byteexact prefix"
    );
    let prior113 = baseline
        .stdout
        .split_inclusive(|byte| *byte == b'\n')
        .take(113)
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(
        digest(&prior113),
        "582319abef694f13103014d445b214ae0289e0d1235f8be3a80f72c825b4fd25",
        "prior113 rows remain byteexact prefix"
    );
    let prior110 = baseline
        .stdout
        .split_inclusive(|byte| *byte == b'\n')
        .take(110)
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(
        digest(&prior110),
        "a019d313b50058e0c3a5027d3945e6a18049dea509e9ed87ff80eda5b6cc4dc6"
    );
    let prior96 = baseline
        .stdout
        .split_inclusive(|byte| *byte == b'\n')
        .take(96)
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(
        digest(&prior96),
        "923fad6a44d1174041a03af11206836c84a30317924d5c882c5bcdfb2a021040"
    );
    let prior_rows = baseline
        .stdout
        .split_inclusive(|byte| *byte == b'\n')
        .take(56)
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(
        digest(&prior_rows),
        "ce50e3d67329038a0cfd87cde87ec5b315f726e401dcc95177f3fc76901874a5",
        "prior56 rows must remain byteexact prefix"
    );

    let prior82 = baseline
        .stdout
        .split_inclusive(|byte| *byte == b'\n')
        .take(82)
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(
        digest(&prior82),
        "9122a60b01c5672b57892dcf09d3af023044d410758f742089b58398902d68bb",
        "prior82 rows remain byteexact prefix"
    );
    let original = Arc::new(
        VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
            jdk_home: jdk.clone(),
            source_files: sources.clone(),
            encoding: OriginalEncoding::Utf8,
            workspace: work.join("owned"),
        })
        .unwrap_or_else(|e| compilation_error(&work, "owned-analysis", e)),
    );
    // Diagnostic census includes unsupported observations; positive helper
    // inventory alone must never silently omit an original production loop.
    let iteration_observations = original.iteration_observations();
    assert_eq!(
        iteration_observations.len(),
        13,
        "complete pinned enhanced-for syntax census"
    );
    let mut iteration_sites = BTreeSet::new();
    let mut iteration_kinds = BTreeMap::<String, usize>::new();
    let iteration_rows = iteration_observations.iter().map(|row| {
        let site = row.original_site().expect("all thirteen original loops have genuine syntax sites");
        assert!(sources.contains(&row.source().to_path_buf()));
        assert!(iteration_sites.insert((row.source().to_path_buf(), site.whole_span().start(), site.whole_span().end())));
        let kind = format!("{:?}", row.kind());
        *iteration_kinds.entry(kind.clone()).or_default() += 1;
        assert_eq!(row.is_supported(), row.frontier().is_empty(), "explicit frontier/status agreement");
        serde_json::json!({"source":row.source(),"whole_start":site.whole_span().start(),"whole_end":site.whole_span().end(),"kind":kind,"supported":row.is_supported(),"frontier":row.frontier()})
    }).collect::<Vec<_>>();
    assert_eq!(
        iteration_kinds,
        BTreeMap::from([("Array".to_string(), 2), ("Iterable".to_string(), 11)]),
        "owned attributed loop kinds, not a char-only syntactic guess"
    );
    std::fs::write(
        work.join("ITERATION-CENSUS.json"),
        serde_json::to_vec_pretty(&iteration_rows).unwrap(),
    )
    .unwrap();
    let units = sources
        .iter()
        .map(|p| SourceUnit::read(p, SourceEncoding::Utf8).unwrap())
        .collect::<Vec<_>>();
    let plan = scaffold::plan(Arc::clone(&original), &units)
        .unwrap_or_else(|e| compilation_error(&work, "headers-plan", e));
    let expected = Arc::new(
        scaffold::compile_headers(
            &plan,
            &JavacRequest {
                jdk_home: jdk.clone(),
                workspace: work.join("headers"),
                classpath: vec![],
            },
        )
        .unwrap_or_else(|e| compilation_error(&work, "headers-javac", e)),
    );
    // The untouched pin has31 SOURCE definitions plus its generated Bridge.
    // Compare exact identities, then extend by the authenticated helper catalog;
    // a larger anonymous class count is not a substitute for this closure.
    let mut definition_binaries = [
        "org.apache.commons.cli.AlreadySelectedException",
        "org.apache.commons.cli.AmbiguousOptionException",
        "org.apache.commons.cli.BasicParser",
        "org.apache.commons.cli.Char",
        "org.apache.commons.cli.CommandLine",
        "org.apache.commons.cli.CommandLine$Builder",
        "org.apache.commons.cli.CommandLineParser",
        "org.apache.commons.cli.Converter",
        "org.apache.commons.cli.DefaultParser",
        "org.apache.commons.cli.DefaultParser$Builder",
        "org.apache.commons.cli.DeprecatedAttributes",
        "org.apache.commons.cli.DeprecatedAttributes$Builder",
        "org.apache.commons.cli.GnuParser",
        "org.apache.commons.cli.HelpFormatter",
        "org.apache.commons.cli.HelpFormatter$Builder",
        "org.apache.commons.cli.HelpFormatter$OptionComparator",
        "org.apache.commons.cli.MissingArgumentException",
        "org.apache.commons.cli.MissingOptionException",
        "org.apache.commons.cli.Option",
        "org.apache.commons.cli.Option$Builder",
        "org.apache.commons.cli.OptionBuilder",
        "org.apache.commons.cli.OptionGroup",
        "org.apache.commons.cli.OptionValidator",
        "org.apache.commons.cli.Options",
        "org.apache.commons.cli.ParseException",
        "org.apache.commons.cli.Parser",
        "org.apache.commons.cli.PatternOptionBuilder",
        "org.apache.commons.cli.PosixParser",
        "org.apache.commons.cli.TypeHandler",
        "org.apache.commons.cli.UnrecognizedOptionException",
        "org.apache.commons.cli.Util",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(definition_binaries.len(), 31);
    assert!(definition_binaries.insert(plan.bridge_binary_name().to_owned()));
    assert_eq!(definition_binaries.len(), 32);
    expected
        .cast_helpers()
        .validate_environment(&original)
        .unwrap();
    let helper = expected
        .cast_helpers()
        .class_key()
        .expect("actual CLI original contains genuine reference-result cast tapes");
    helper.validate_in(&expected).unwrap();
    assert!(
        definition_binaries.insert(helper.binary_name().to_owned()),
        "compiler helper must not impersonate an original definition"
    );
    assert_eq!(
        expected
            .classes()
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>(),
        definition_binaries
    );
    let definition_hashes = definition_binaries
        .iter()
        .map(|binary| {
            (
                binary.clone(),
                digest(
                    expected
                        .class_bytes(binary)
                        .expect("exact original/helper definition bytes"),
                ),
            )
        })
        .collect::<BTreeMap<_, _>>();
    std::fs::write(
        work.join("DEFINITION-CENSUS.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "original_definition_count":32,"helper_binary":helper.binary_name(),
            "helper_sha256":digest(expected.class_bytes(helper.binary_name()).unwrap()),
            "actual_definitions":definition_hashes,
        }))
        .unwrap(),
    )
    .unwrap();
    let parsed = units
        .iter()
        .map(|u| crate::parser::parse_java_source(u.source()))
        .collect::<Vec<_>>();
    let context = original
        .type_selection_context(
            &sources
                .iter()
                .zip(&parsed)
                .map(|(p, u)| (p.clone(), OriginalTypeUnitRole::Primary, u))
                .collect::<Vec<_>>(),
        )
        .unwrap();
    let inputs = sources
        .iter()
        .zip(&units)
        .zip(&parsed)
        .map(|((p, u), parsed)| OriginalTypeSelectionInput {
            path: Some(p.as_path()),
            role: OriginalTypeUnitRole::Primary,
            source: u.source(),
            program: &parsed.program,
        })
        .collect::<Vec<_>>();
    let census = context.validate_raw_units(&inputs).unwrap();
    let mut method_ids = Vec::<OriginalDeclarationId>::new();
    let mut field_ids = Vec::<OriginalDeclarationId>::new();
    let mut public_ctors = Vec::<OriginalDeclarationId>::new();
    let mut private_ctors = Vec::<OriginalDeclarationId>::new();
    let mut exception_ctors = Vec::<OriginalDeclarationId>::new();
    let mut selection_rows = Vec::new();
    let getters = [
        ("getOpt", "()Ljava/lang/String;"),
        ("getLongOpt", "()Ljava/lang/String;"),
        ("getDescription", "()Ljava/lang/String;"),
        ("getArgs", "()I"),
        ("getArgName", "()Ljava/lang/String;"),
        ("getType", "()Ljava/lang/Object;"),
        ("getValueSeparator", "()C"),
        ("setValueSeparator", "(C)V"),
        ("acceptsArg", "()Z"),
        ("add", "(Ljava/lang/String;)V"),
        ("clearValues", "()V"),
        ("hasValueSeparator", "()Z"),
        ("processValue", "(Ljava/lang/String;)V"),
        ("hasArg", "()Z"),
        ("hasArgs", "()Z"),
        ("hasLongOpt", "()Z"),
        ("hasOptionalArg", "()Z"),
        ("isRequired", "()Z"),
        ("getSince", "()Ljava/lang/String;"),
        ("getValuesList", "()Ljava/util/List;"),
        (
            "getDeprecated",
            "()Lorg/apache/commons/cli/DeprecatedAttributes;",
        ),
        (
            "builder",
            "(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",
        ),
        ("getKey", "()Ljava/lang/String;"),
        ("setRequired", "(Z)V"),
    ];
    let builder_methods = [
        ("toType", "(Ljava/lang/Class;)Ljava/lang/Class;"),
        (
            "argName",
            "(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",
        ),
        ("build", "()Lorg/apache/commons/cli/Option;"),
        (
            "desc",
            "(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",
        ),
        (
            "longOpt",
            "(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",
        ),
        ("numberOfArgs", "(I)Lorg/apache/commons/cli/Option$Builder;"),
        (
            "option",
            "(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",
        ),
        ("optionalArg", "(Z)Lorg/apache/commons/cli/Option$Builder;"),
        ("required", "(Z)Lorg/apache/commons/cli/Option$Builder;"),
        (
            "since",
            "(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",
        ),
        (
            "type",
            "(Ljava/lang/Class;)Lorg/apache/commons/cli/Option$Builder;",
        ),
        (
            "valueSeparator",
            "(C)Lorg/apache/commons/cli/Option$Builder;",
        ),
    ];
    let validator_methods = [
        ("isValidChar", "(C)Z"),
        ("isValidOpt", "(C)Z"),
        ("search", "([CC)Z"),
        ("validate", "(Ljava/lang/String;)Ljava/lang/String;"),
    ];
    let options_methods = [
        ("getMatchingOptions", "(Ljava/lang/String;)Ljava/util/List;"),
        (
            "addOption",
            "(Lorg/apache/commons/cli/Option;)Lorg/apache/commons/cli/Options;",
        ),
        (
            "addOptionGroup",
            "(Lorg/apache/commons/cli/OptionGroup;)Lorg/apache/commons/cli/Options;",
        ),
        ("getOptionGroups", "()Ljava/util/Collection;"),
        ("getOptions", "()Ljava/util/Collection;"),
        ("helpOptions", "()Ljava/util/List;"),
    ];
    let group_methods = [
        ("getOptions", "()Ljava/util/Collection;"),
        ("isRequired", "()Z"),
        ("setRequired", "(Z)V"),
        ("getSelected", "()Ljava/lang/String;"),
        ("setSelected", "(Lorg/apache/commons/cli/Option;)V"),
        ("toString", "()Ljava/lang/String;"),
    ];
    let util_methods = [
        ("isEmpty", "(Ljava/lang/String;)Z"),
        (
            "stripLeadingHyphens",
            "(Ljava/lang/String;)Ljava/lang/String;",
        ),
    ];
    let ambiguous_methods = [
        (
            "createMessage",
            "(Ljava/lang/String;Ljava/util/Collection;)Ljava/lang/String;",
        ),
        ("getMatchingOptions", "()Ljava/util/Collection;"),
    ];
    let unrecognized_methods = [("getOption", "()Ljava/lang/String;")];
    let already_methods = [
        ("getOption", "()Lorg/apache/commons/cli/Option;"),
        ("getOptionGroup", "()Lorg/apache/commons/cli/OptionGroup;"),
    ];
    let missing_methods = [
        ("createMessage", "(Ljava/util/List;)Ljava/lang/String;"),
        ("getMissingOptions", "()Ljava/util/List;"),
    ];
    let ctor_descriptors = [
        "(Ljava/lang/String;ZLjava/lang/String;)V",
        "(Ljava/lang/String;Ljava/lang/String;)V",
        "(Ljava/lang/String;Ljava/lang/String;ZLjava/lang/String;)V",
    ]
    .into_iter()
    .collect::<BTreeSet<_>>();
    let mut observed_ctors = BTreeSet::new();
    let mut observed_methods = BTreeSet::new();
    let mut observed_fields = BTreeSet::new();
    fn owners<'a>(
        types: &'a [crate::java_ir::TypeDecl],
        out: &mut Vec<&'a crate::java_ir::TypeDecl>,
    ) {
        for owner in types {
            out.push(owner);
            for member in &owner.members {
                if let Member::Type(child) = member {
                    owners(std::slice::from_ref(child), out);
                }
            }
        }
    }
    for (unit_index, parsed) in parsed.iter().enumerate() {
        let mut declarations = Vec::new();
        owners(&parsed.program.types, &mut declarations);
        for owner in declarations {
            let binary = &owner.source_names.as_ref().unwrap().binary;
            let wanted: &[(&str, &str)] = match binary.as_str() {
                "org.apache.commons.cli.Option" => &getters,
                "org.apache.commons.cli.Option$Builder" => &builder_methods,
                "org.apache.commons.cli.OptionValidator" => &validator_methods,
                "org.apache.commons.cli.Options" => &options_methods,
                "org.apache.commons.cli.OptionGroup" => &group_methods,
                "org.apache.commons.cli.Util" => &util_methods,
                "org.apache.commons.cli.AmbiguousOptionException" => &ambiguous_methods,
                "org.apache.commons.cli.UnrecognizedOptionException" => &unrecognized_methods,
                "org.apache.commons.cli.AlreadySelectedException" => &already_methods,
                "org.apache.commons.cli.MissingOptionException" => &missing_methods,
                _ => continue,
            };
            let validator = binary.ends_with(".OptionValidator");
            let builder = binary.ends_with(".Option$Builder");
            let options_owner = binary == "org.apache.commons.cli.Options";
            let util_owner = binary == "org.apache.commons.cli.Util";
            let group_owner = binary == "org.apache.commons.cli.OptionGroup";
            let header =
                crate::jvm_class_metadata::parse(expected.class_bytes(binary).unwrap()).unwrap();
            let type_unit = census.unit(unit_index).unwrap();
            let original_owner = owner
                .source_names
                .as_ref()
                .unwrap()
                .original_declaration
                .as_ref()
                .unwrap();
            for member in &owner.members {
                match member {
                    Member::Method(method)
                        if wanted.iter().any(|(name, _)| *name == method.name) =>
                    {
                        let id = method
                            .original_type_context
                            .as_ref()
                            .unwrap()
                            .named_declaration_at(method.span, "method_declaration")
                            .unwrap();
                        assert!(id.is_direct_method_of(original_owner));
                        let mut desc = "(".to_owned();
                        for index in 0..method.params.len() {
                            desc.push_str(&descriptor(
                                type_unit
                                    .method_parameter(method, index)
                                    .unwrap()
                                    .selected(),
                            ));
                        }
                        desc.push(')');
                        desc.push_str(&descriptor(
                            type_unit.method_return(method).unwrap().selected(),
                        ));
                        if !wanted.iter().any(|(name, expected)| {
                            *name == id.original_name() && *expected == desc
                        }) {
                            continue;
                        }
                        let compiled = header
                            .methods()
                            .iter()
                            .filter(|m| m.name() == id.original_name() && m.descriptor() == desc)
                            .collect::<Vec<_>>();
                        assert_eq!(compiled.len(), 1);
                        assert_eq!(compiled[0].flags() & 0x051f, flags(&method.modifiers));
                        // Stateful Option coverage includes the original private
                        // and package-private helpers, with their access intact.
                        let stateful_access =
                            match (binary.as_str(), id.original_name(), desc.as_str()) {
                                ("org.apache.commons.cli.Option", "acceptsArg", "()Z")
                                | ("org.apache.commons.cli.Option", "clearValues", "()V")
                                | (
                                    "org.apache.commons.cli.Option",
                                    "processValue",
                                    "(Ljava/lang/String;)V",
                                ) => Some(0),
                                (
                                    "org.apache.commons.cli.Option",
                                    "add",
                                    "(Ljava/lang/String;)V",
                                ) => Some(0x0002),
                                ("org.apache.commons.cli.Option", "hasValueSeparator", "()Z") => {
                                    Some(0x0001)
                                }
                                (
                                    "org.apache.commons.cli.Options",
                                    "getOptionGroups",
                                    "()Ljava/util/Collection;",
                                )
                                | (
                                    "org.apache.commons.cli.Options",
                                    "helpOptions",
                                    "()Ljava/util/List;",
                                ) => Some(0),
                                (
                                    "org.apache.commons.cli.AmbiguousOptionException",
                                    "createMessage",
                                    "(Ljava/lang/String;Ljava/util/Collection;)Ljava/lang/String;",
                                ) => Some(0x000a),
                                (
                                    "org.apache.commons.cli.MissingOptionException",
                                    "createMessage",
                                    "(Ljava/util/List;)Ljava/lang/String;",
                                ) => Some(0x000a),
                                _ => None,
                            };
                        if let Some(access) = stateful_access {
                            assert_eq!(flags(&method.modifiers) & 0x000f, access);
                        } else if util_owner {
                            assert!(method.modifiers.contains(&Modifier::Static));
                            assert_eq!(flags(&method.modifiers) & 0x000f, 0x0008);
                        } else if validator || (builder && id.original_name() == "toType") {
                            assert!(method.modifiers.contains(&Modifier::Static));
                        } else {
                            assert!(method.modifiers.contains(&Modifier::Public));
                        }
                        assert!(observed_methods.insert((
                            binary.clone(),
                            id.original_name().to_owned(),
                            desc.clone()
                        )));
                        method_ids.push(id.clone());
                        selection_rows.push(format!(
                            "method {binary}.{} {desc} flags={:x}",
                            id.original_name(),
                            compiled[0].flags()
                        ));
                    }
                    Member::Constructor(ctor)
                        if binary == "org.apache.commons.cli.Option"
                            || builder
                            || binary == "org.apache.commons.cli.AmbiguousOptionException"
                            || binary == "org.apache.commons.cli.UnrecognizedOptionException"
                            || binary == "org.apache.commons.cli.AlreadySelectedException"
                            || binary == "org.apache.commons.cli.MissingOptionException" =>
                    {
                        let id = ctor
                            .original_type_context
                            .as_ref()
                            .unwrap()
                            .named_declaration_at(ctor.span, "constructor_declaration")
                            .unwrap();
                        assert!(id.is_direct_constructor_of(original_owner));
                        let mut desc = "(".to_owned();
                        for index in 0..ctor.params.len() {
                            desc.push_str(&descriptor(
                                type_unit
                                    .constructor_parameter(ctor, index)
                                    .unwrap()
                                    .selected(),
                            ));
                        }
                        desc.push_str(")V");
                        let compiled = header
                            .methods()
                            .iter()
                            .filter(|m| m.name() == "<init>" && m.descriptor() == desc)
                            .collect::<Vec<_>>();
                        assert_eq!(compiled.len(), 1);
                        assert_eq!(compiled[0].flags() & 0x051f, flags(&ctor.modifiers));
                        let exception_descriptors: Option<&[&str]> = match binary.as_str() {
                            "org.apache.commons.cli.AmbiguousOptionException" => {
                                Some(&["(Ljava/lang/String;Ljava/util/Collection;)V"])
                            }
                            "org.apache.commons.cli.UnrecognizedOptionException" => {
                                Some(&["(Ljava/lang/String;Ljava/lang/String;)V"])
                            }
                            "org.apache.commons.cli.AlreadySelectedException" => Some(&[
                                "(Lorg/apache/commons/cli/OptionGroup;Lorg/apache/commons/cli/Option;)V",
                                "(Ljava/lang/String;)V",
                                "(Ljava/lang/String;Lorg/apache/commons/cli/OptionGroup;Lorg/apache/commons/cli/Option;)V",
                            ]),
                            "org.apache.commons.cli.MissingOptionException" => {
                                Some(&["(Ljava/util/List;)V", "(Ljava/lang/String;)V"])
                            }
                            _ => None,
                        };
                        if let Some(expected) = exception_descriptors {
                            if !expected.contains(&desc.as_str()) {
                                continue;
                            }
                            if binary == "org.apache.commons.cli.AlreadySelectedException"
                                && desc
                                    == "(Ljava/lang/String;Lorg/apache/commons/cli/OptionGroup;Lorg/apache/commons/cli/Option;)V"
                            {
                                assert!(ctor.modifiers.contains(&Modifier::Private));
                            } else {
                                assert!(ctor.modifiers.contains(&Modifier::Public));
                            }
                            exception_ctors.push(id.clone());
                        } else if ctor.modifiers.contains(&Modifier::Public) {
                            assert!(!builder);
                            assert!(ctor_descriptors.contains(desc.as_str()));
                            observed_ctors.insert(desc.clone());
                            public_ctors.push(id.clone());
                        } else {
                            assert!(ctor.modifiers.contains(&Modifier::Private));
                            assert_eq!(
                                desc,
                                if builder {
                                    "(Ljava/lang/String;)V"
                                } else {
                                    "(Lorg/apache/commons/cli/Option$Builder;)V"
                                }
                            );
                            private_ctors.push(id.clone());
                        }
                        selection_rows.push(format!(
                            "constructor {binary} {desc} flags={:x}",
                            compiled[0].flags()
                        ));
                    }
                    Member::Field(field) if field.initializer.is_some() => {
                        let id = field.original_type_use.as_ref().unwrap().declaration();
                        let expected_descriptor = if options_owner {
                            match id.original_name() {
                                "shortOpts" | "longOpts" | "optionGroups" => "Ljava/util/Map;",
                                "requiredOpts" => "Ljava/util/List;",
                                _ => continue,
                            }
                        } else if group_owner {
                            match id.original_name() {
                                "optionMap" => "Ljava/util/Map;",
                                _ => continue,
                            }
                        } else if util_owner {
                            match id.original_name() {
                                "EMPTY_STRING_ARRAY" => "[Ljava/lang/String;",
                                _ => continue,
                            }
                        } else {
                            match (validator, builder, id.original_name()) {
                                (
                                    true,
                                    false,
                                    "ADDITIONAL_OPTION_CHARS" | "ADDITIONAL_LONG_CHARS",
                                ) => "[C",
                                (false, true, "DEFAULT_TYPE" | "type") => "Ljava/lang/Class;",
                                (false, _, "argCount") => "I",
                                (false, false, "type") => "Ljava/lang/Class;",
                                (false, false, "values") => "Ljava/util/List;",
                                (false, false, "EMPTY_ARRAY") => "[Lorg/apache/commons/cli/Option;",
                                _ => continue,
                            }
                        };
                        assert!(id.is_direct_field_of(original_owner));
                        let desc = descriptor(type_unit.field(field).unwrap().selected());
                        assert_eq!(desc, expected_descriptor);
                        let compiled = header
                            .fields()
                            .iter()
                            .filter(|f| f.name() == id.original_name() && f.descriptor() == desc)
                            .collect::<Vec<_>>();
                        assert_eq!(compiled.len(), 1);
                        assert_eq!(
                            compiled[0].flags() & 0x005f,
                            flags(&field.modifiers) & 0x005f
                        );
                        assert!(
                            observed_fields.insert((binary.clone(), id.original_name().to_owned()))
                        );
                        field_ids.push(id.clone());
                        selection_rows
                            .push(format!("field {binary}.{} {desc}", id.original_name()));
                    }
                    _ => {}
                }
            }
        }
    }
    let expected_methods = [
        ("org.apache.commons.cli.Option", getters.as_slice()),
        ("org.apache.commons.cli.Options", options_methods.as_slice()),
        (
            "org.apache.commons.cli.OptionGroup",
            group_methods.as_slice(),
        ),
        ("org.apache.commons.cli.Util", util_methods.as_slice()),
        (
            "org.apache.commons.cli.AmbiguousOptionException",
            ambiguous_methods.as_slice(),
        ),
        (
            "org.apache.commons.cli.UnrecognizedOptionException",
            unrecognized_methods.as_slice(),
        ),
        (
            "org.apache.commons.cli.AlreadySelectedException",
            already_methods.as_slice(),
        ),
        (
            "org.apache.commons.cli.MissingOptionException",
            missing_methods.as_slice(),
        ),
        (
            "org.apache.commons.cli.Option$Builder",
            builder_methods.as_slice(),
        ),
        (
            "org.apache.commons.cli.OptionValidator",
            validator_methods.as_slice(),
        ),
    ]
    .into_iter()
    .flat_map(|(owner, methods)| {
        methods
            .iter()
            .map(move |(name, desc)| (owner.to_owned(), (*name).to_owned(), (*desc).to_owned()))
    })
    .collect::<BTreeSet<_>>();
    assert_eq!(
        observed_methods, expected_methods,
        "exact selected original methods including overload descriptors"
    );
    assert_eq!(observed_fields.len(), 15);
    assert_eq!(
        observed_ctors,
        ctor_descriptors.into_iter().map(str::to_owned).collect()
    );
    assert_eq!(method_ids.len(), expected_methods.len());
    for (index, id) in method_ids.iter().enumerate() {
        assert!(
            !method_ids[..index].contains(id),
            "duplicate original method declaration"
        );
    }
    assert_eq!(field_ids.len(), 15);
    assert_eq!(public_ctors.len(), 3);
    assert_eq!(private_ctors.len(), 2);
    assert_eq!(exception_ctors.len(), 7);
    let ids = plan
        .callbacks()
        .iter()
        .filter(|site| match (site.kind(), site.declaration()) {
            (CallbackKind::MethodBody, Some(id)) => method_ids.contains(id),
            (CallbackKind::FieldInitializerRhs, Some(id)) => field_ids.contains(id),
            (CallbackKind::ConstructorArgument, Some(id)) => exception_ctors.contains(id),
            (CallbackKind::ConstructorStatements | CallbackKind::ConstructorFinalRhs, Some(id)) => {
                public_ctors.contains(id)
                    || private_ctors.contains(id)
                    || exception_ctors.contains(id)
            }
            _ => false,
        })
        .map(|site| site.id())
        .collect::<Vec<_>>();
    assert_eq!(
        ids.len(),
        93,
        "complete selected Builder/state/Options/exception-construction milestone"
    );
    assert_eq!(
        ids.iter().copied().collect::<BTreeSet<_>>().len(),
        ids.len()
    );
    for id in &method_ids {
        assert_eq!(
            plan.callbacks()
                .iter()
                .filter(|s| s.kind() == CallbackKind::MethodBody
                    && s.declaration() == Some(id)
                    && ids.contains(&s.id()))
                .count(),
            1,
            "selected original method body omitted"
        );
    }
    for id in &field_ids {
        assert_eq!(
            plan.callbacks()
                .iter()
                .filter(|s| s.kind() == CallbackKind::FieldInitializerRhs
                    && s.declaration() == Some(id)
                    && ids.contains(&s.id()))
                .count(),
            1,
            "selected original field RHS omitted"
        );
    }
    let private_sites = plan
        .callbacks()
        .iter()
        .filter(|s| s.declaration().is_some_and(|id| private_ctors.contains(id)))
        .collect::<Vec<_>>();
    assert_eq!(
        private_sites.len(),
        6,
        "all five private Option(Builder) actions and the Builder(String) body must be selected"
    );
    assert!(
        plan.callbacks()
            .iter()
            .any(|s| s.kind() == CallbackKind::ConstructorFinalRhs && ids.contains(&s.id()))
    );
    assert!(
        plan.callbacks()
            .iter()
            .any(|s| s.kind() == CallbackKind::ConstructorStatements && ids.contains(&s.id()))
    );

    assert!(
        plan.callbacks()
            .iter()
            .filter(|s| s.declaration().is_some_and(|id| private_ctors.contains(id)))
            .all(|s| ids.contains(&s.id()))
    );
    assert!(
        plan.callbacks()
            .iter()
            .filter(|s| s.declaration().is_some_and(|id| public_ctors.contains(id)))
            .all(|s| s.kind() != CallbackKind::ConstructorArgument)
    );
    assert_eq!(
        plan.callbacks().len(),
        420,
        "complete untouched CLI callback manifest"
    );
    let prior_callbacks = [
        214, 215, 216, 217, 218, 219, 220, 224, 228, 229, 230, 231, 233, 234, 235, 237, 238, 240,
        241, 242, 243, 244, 245, 246, 247, 248, 249, 250, 251, 258, 259, 261, 262, 265, 266, 267,
        268, 273, 274, 275, 277, 279, 281, 284, 296, 332, 333, 334, 335, 336, 337,
    ];
    assert!(
        prior_callbacks.iter().all(|id| ids.contains(id)),
        "prior51 callback coverage must remain selected"
    );
    let expected_callbacks = prior_callbacks
        .into_iter()
        .chain([252, 253, 255, 282, 285])
        .chain([338, 339, 340, 341, 349, 415, 417, 419])
        .chain([264, 293, 322, 325, 327, 329, 342, 346, 352, 353, 358])
        .chain([5, 6, 7, 8, 413, 414])
        .chain([0, 1, 2, 3, 4, 210, 211, 212, 213, 326, 330, 331])
        .collect::<BTreeSet<_>>();
    assert_eq!(
        ids.iter().copied().collect::<BTreeSet<_>>(),
        expected_callbacks,
        "only exact AlreadySelected/MissingOption closure may join prior81"
    );

    let unbound=plan.callbacks().iter().filter(|s|!ids.contains(&s.id())).map(|s|serde_json::json!({"id":s.id(),"kind":format!("{:?}",s.kind()),"owner":s.owner().original_name(),"source":s.source(),"range":s.original_range()})).collect::<Vec<_>>();
    let expected_unbound = 420usize - expected_callbacks.len();
    assert_eq!(
        unbound.len(),
        expected_unbound,
        "exact complement of the checked420 source census and selected original callback inventory"
    );
    std::fs::write(work.join("SELECTION.json"),serde_json::to_vec_pretty(&serde_json::json!({"selected":ids,"declarations":selection_rows,"unbound":unbound,"private_builder_constructors":"exact original Option(Builder) and Builder(String) actions selected"})).unwrap()).unwrap();
    let component = jvm_component::compile_selected_callbacks(
        &jvm_component::Request {
            source_files: sources.clone(),
            jdk_home: jdk.clone(),
            workspace: work.join("compiler"),
            canonical_owner: "org.apache.commons.cli.Option".into(),
            methods: vec![],
        },
        Arc::clone(&original),
        Arc::clone(&expected),
        &ids,
    )
    .unwrap_or_else(|e| compilation_error(&work, "selected-production", e));
    assert_eq!(unbound.len(), expected_unbound, "checked original callback complement remains unchanged after generation");
    assert_eq!(component.unbound_callbacks.len(), unbound.len());
    let project = work.join("generated");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("Cargo.toml"),format!("[package]\nname=\"actual-cli-selected-callback-probe\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\njava2rust-jvm={{path={:?}}}\n",runtime)).unwrap();
    std::fs::write(project.join("src/component.rs"), component.rust).unwrap();
    std::fs::write(project.join("src/main.rs"), CALLER).unwrap();
    for (path, bytes) in component.assets {
        assert!(
            !path.is_absolute()
                && !path
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
        );
        let p = project.join("src").join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes.as_ref()).unwrap();
    }
    let target = std::env::var_os("JAVA2RUST_JVM_CLI_CALLBACK_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("new-java2rust-jvm-cli-callback-target"));
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    std::fs::write(work.join("ENVIRONMENT.json"),serde_json::to_vec_pretty(&serde_json::json!({"RUST_MIN_STACK":"8388608","CARGO_TARGET_DIR":target,"CARGO_PROFILE_DEV_INCREMENTAL":"false","JAVA2RUST_JVM_JDK":jdk,"generated_classpath":"","check_jni":true})).unwrap()).unwrap();
    let actual = run(
        &work,
        "generated-cargo",
        clean_java(&mut Command::new(cargo))
            .args(["run", "--offline", "--quiet", "--manifest-path"])
            .arg(project.join("Cargo.toml"))
            .current_dir(&project)
            .env("JAVA2RUST_JVM_JDK", &jdk)
            .env("CARGO_TARGET_DIR", &target)
            .env("CARGO_NET_OFFLINE", "true")
            .env("CARGO_PROFILE_DEV_OPT_LEVEL", "0")
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .env("CARGO_PROFILE_DEV_INCREMENTAL", "false")
            .env("CARGO_INCREMENTAL", "0")
            .env("RUST_MIN_STACK", "8388608")
            .env("LD_LIBRARY_PATH", jdk.join("lib/server")),
    );
    assert_eq!(
        actual.stdout,
        baseline.stdout,
        "exact original JDK/generated production selected callback parity; artifacts: {}",
        work.display()
    );
    let stderr = String::from_utf8_lossy(&actual.stderr);
    assert!(
        !stderr.contains("WARNING in native method")
            && !stderr.contains("FATAL ERROR in native method"),
        "{stderr}"
    );
    original.validate_unchanged().unwrap();
    expected.plan().validate_unchanged().unwrap();
    let after = pin_rows(&pin, &work, "after");
    assert_eq!(after, before);
    let tools_after = protected
        .iter()
        .map(|p| (p.clone(), hash(p)))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(tools_before, tools_after);
    std::fs::write(work.join("RESULT.json"),serde_json::to_vec_pretty(&serde_json::json!({"status":"PASS_SELECTED_ACTUAL_CLI_COMPONENT_PARITY_NOT_WHOLE_SOURCE_AUTHORITY","pin_before":before,"pin_after":after,"tools_before":tools_before,"tools_after":tools_after,"selected":ids,"unbound":unbound,"definition_classes":expected.classes().len(),"original_rows":131,"prior120_stdout_sha256":"fc5a81374074698bdc8477c412661e95511bc3035aecdfbb45fdf4e88ebcdefa","prior113_stdout_sha256":"582319abef694f13103014d445b214ae0289e0d1235f8be3a80f72c825b4fd25","prior110_stdout_sha256":"a019d313b50058e0c3a5027d3945e6a18049dea509e9ed87ff80eda5b6cc4dc6","prior96_stdout_sha256":"923fad6a44d1174041a03af11206836c84a30317924d5c882c5bcdfb2a021040","prior82_stdout_sha256":"9122a60b01c5672b57892dcf09d3af023044d410758f742089b58398902d68bb","external_target":target,"stdout_sha256":digest(&actual.stdout)})).unwrap()).unwrap();
}
