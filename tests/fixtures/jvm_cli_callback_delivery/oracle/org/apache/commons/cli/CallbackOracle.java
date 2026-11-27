package org.apache.commons.cli;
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
