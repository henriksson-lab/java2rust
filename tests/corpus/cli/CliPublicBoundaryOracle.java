package oracle;
import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.util.function.*;
import org.apache.commons.cli.*;

/** Public observations only; no CLI implementation code is reproduced. */
public final class CliPublicBoundaryOracle {
    interface Case { String run() throws Throwable; }
    interface Action { void run() throws Throwable; }
    static int failures;
    static void require(boolean condition,String label) { if(!condition)throw new AssertionError(label); }
    static Throwable failure(Action action) { try {action.run();}catch(Throwable e){return e;}throw new AssertionError("expected failure"); }
    static String escaped(String s){return s.replace("\\","\\\\").replace("\r","\\r").replace("\n","\\n").replace("\t","\\t");}
    static void test(String id,Case c){try{System.out.println(id+"\tPASS|"+escaped(c.run()));}catch(Throwable t){failures++;System.out.println(id+"\tFAIL|"+t.getClass().getName()+"|"+escaped(String.valueOf(t.getMessage())));t.printStackTrace(System.err);}}
    static final class Setup {
        final Option n=Option.builder("n").longOpt("number").hasArg().type(Integer.class).build();
        final Option z=Option.builder("z").hasArg().type(Integer.class).build();
        final Option f=Option.builder("f").type(Integer.class).build();
        final OptionGroup group=new OptionGroup().addOption(n).addOption(z);
        final Options options=new Options().addOptionGroup(group).addOption(f);
        final CommandLine line;
        Setup()throws Exception {line=new DefaultParser().parse(options,new String[]{"-n","7","-f"});}
    }
    static String selectorOverloads()throws Exception{
        Setup s=new Setup();int[] calls={0};Supplier<String> d=()->{calls[0]++;return "fallback";};
        require("7".equals(s.line.getOptionValue(s.group)),"group no default");
        require("D".equals(s.line.getOptionValue("missing","D")),"String default");
        require("7".equals(s.line.getOptionValue(s.n,d)),"Option supplier present");
        require("7".equals(s.line.getOptionValue(s.group,d)),"group supplier present");
        require(calls[0]==0,"present values do not invoke suppliers");return "7|D|7|7|0";
    }
    static String typedSelectors()throws Exception{
        Setup s=new Setup();Integer named=s.line.getParsedOptionValue("number");Integer grouped=s.line.getParsedOptionValue(s.group);
        require(named==7&&grouped==7,"typed named/group values");return named+"|"+grouped;
    }
    static String typedDefaults()throws Exception{
        Setup s=new Setup();int[] calls={0};Supplier<Integer>d=()->{calls[0]++;return 42;};
        require(s.line.<Integer>getParsedOptionValue('x',41)==41,"char default");
        require(s.line.<Integer>getParsedOptionValue("missing",42)==42,"String default");
        require(s.line.<Integer>getParsedOptionValue((Option)null,43)==43,"Option default");
        require(s.line.<Integer>getParsedOptionValue((OptionGroup)null,44)==44,"group default");
        require(s.line.<Integer>getParsedOptionValue('n',d)==7,"char supplier present");
        require(s.line.<Integer>getParsedOptionValue("missing",d)==42,"String supplier absent");
        require(calls[0]==1,"one typed supplier invocation");return "41|42|43|44|7|42|1";
    }
    static String groupSupplierBoundaries()throws Exception{
        Setup s=new Setup();IllegalStateException sentinel=new IllegalStateException("group-sentinel");Supplier<Integer>d=()->{throw sentinel;};
        require(failure(()->s.line.getParsedOptionValue((OptionGroup)null,d))==sentinel,"null group outside catch");
        OptionGroup unselected=new OptionGroup().addOption(s.f);require(failure(()->s.line.getParsedOptionValue(unselected,d))==sentinel,"unselected outside catch");
        unselected.setSelected(s.f);Throwable t=failure(()->s.line.getParsedOptionValue(unselected,d));
        require(t instanceof ParseException&&t.getCause()==sentinel,"selected empty delegates into catch");
        int[] calls={0};require(s.line.<Integer>getParsedOptionValue(s.group,()->{calls[0]++;return 9;})==7&&calls[0]==0,"selected valued group lazy default");return "outsideSame|outsideSame|wrappedSame|7|0";
    }
    static String repeatedSelectors()throws Exception{
        Option n=Option.builder("n").longOpt("number").hasArg().build();OptionGroup g=new OptionGroup().addOption(n);
        CommandLine c=new DefaultParser().parse(new Options().addOptionGroup(g),new String[]{"-n","one","-n","two"});
        String[] expected={"one","two"};require(Arrays.equals(c.getOptionValues('n'),expected),"char repeated");require(Arrays.equals(c.getOptionValues("number"),expected),"String repeated");require(Arrays.equals(c.getOptionValues(n),expected),"Option repeated");require(Arrays.equals(c.getOptionValues(g),expected),"group repeated");
        require(c.getOptionValues((Option)null)==null&&c.getOptionValues((OptionGroup)null)==null,"null selectors");return Arrays.toString(expected);
    }
    static String propertiesPairs()throws Exception{
        Option d=Option.builder("D").longOpt("define").hasArgs().valueSeparator('=').build();
        CommandLine c=new DefaultParser().parse(new Options().addOption(d),new String[]{"-Dkey=value","-Dflag"});
        Properties p=c.getOptionProperties("define"),q=c.getOptionProperties(d);
        require(p.size()==2&&p.containsKey("key")&&p.containsKey("flag")&&"value".equals(p.getProperty("key"))&&"true".equals(p.getProperty("flag")),"String selector own property pairs and odd flag");
        require(q.size()==2&&q.containsKey("key")&&q.containsKey("flag")&&"value".equals(q.getProperty("key"))&&"true".equals(q.getProperty("flag")),"Option selector own property pairs and odd flag");
        p.setProperty("key","changed");require("changed".equals(p.getProperty("key"))&&"value".equals(q.getProperty("key")),"selector Properties detached");
        Properties fresh=c.getOptionProperties(d);require(fresh.size()==2&&fresh.containsKey("key")&&fresh.containsKey("flag")&&"value".equals(fresh.getProperty("key"))&&"true".equals(fresh.getProperty("flag")),"Properties result detached");
        q.setProperty("flag","other");require("true".equals(p.getProperty("flag"))&&"true".equals(fresh.getProperty("flag")),"other selector independently detached");return "key=value|flag=true|detached";
    }
    static String snapshotVsList(){
        CommandLine c=CommandLine.builder().addArg("first").build();String[] a=c.getArgs();a[0]="changed";
        require("first".equals(c.getArgList().get(0)),"args array detached");c.getArgList().add("second");require(Arrays.equals(c.getArgs(),new String[]{"first","second"}),"arglist retained live");
        Option n=Option.builder("n").hasArg().build();n.getValuesList().add("value");CommandLine with=CommandLine.builder().addOption(n).build();Option[] os=with.getOptions();require(os[0]==n,"option header retained");os[0]=null;require(with.getOptions()[0]==n,"options array detached");return "[first, second]|sameOption|arrayDetached";
    }
    static String sharedBuilderLists(){
        Option a=new Option("a","A"),b=new Option("b","B");CommandLine.Builder builder=CommandLine.builder().addArg("one").addOption(a);CommandLine first=builder.build();
        builder.addArg(null).addOption(null).addArg("two").addOption(b);CommandLine second=builder.build();
        require(first!=second&&first.getArgList()==second.getArgList(),"distinct products shared args");require(first.getArgs().length==2&&first.hasOption(b),"earlier product sees builder additions");
        first.getArgList().add("three");require(second.getArgs().length==3,"shared list mutation");return "distinctProducts|sameArgs|3|2";
    }
    static String groupReset()throws Exception{
        Option a=Option.builder("a").hasArg().build(),b=Option.builder("b").hasArg().build();OptionGroup g=new OptionGroup().addOption(a).addOption(b);DefaultParser parser=new DefaultParser();Options opts=new Options().addOptionGroup(g);
        CommandLine old=parser.parse(opts,new String[]{"-a","A"});require("a".equals(g.getSelected()),"first selected");CommandLine next=parser.parse(opts,new String[]{"-b","B"});
        require("b".equals(g.getSelected())&&"A".equals(old.getOptionValue(a))&&"B".equals(next.getOptionValue(g)),"reset and retained old option");require(old.getOptionValue(g)==null,"old command line sees current group selector");return "b|A|B|null";
    }
    static String requiredGroup()throws Exception{
        Option a=new Option("a","A"),b=new Option("b","B");OptionGroup g=new OptionGroup().addOption(a).addOption(b);g.setRequired(true);Options opts=new Options().addOptionGroup(g);
        Throwable t=failure(()->new DefaultParser().parse(opts,new String[0]));require(t instanceof MissingOptionException,"required group error");List<?>missing=((MissingOptionException)t).getMissingOptions();require(missing.size()==1&&missing.get(0)==g,"missing payload retains group");
        Throwable conflict=failure(()->new DefaultParser().parse(opts,new String[]{"-a","-b"}));require(conflict instanceof AlreadySelectedException&&((AlreadySelectedException)conflict).getOptionGroup()==g&&"b".equals(((AlreadySelectedException)conflict).getOption().getOpt()),"conflict payload");return "sameMissingGroup|sameConflictGroup|b";
    }
    static String clusterOptionalUnlimited()throws Exception{
        Options opts=new Options().addOption("a","A").addOption("b","B").addOption(Option.builder("n").hasArg().build()).addOption(Option.builder("o").hasArg().optionalArg(true).build()).addOption(Option.builder("m").hasArgs().build());
        CommandLine c=new DefaultParser().parse(opts,new String[]{"-ab","-n","-3","-o","-m","x","y","--","tail"});
        require(c.hasOption('a')&&c.hasOption('b')&&"-3".equals(c.getOptionValue('n')),"cluster and negative argument");require(c.hasOption('o')&&c.getOptionValue('o')==null,"optional no value");require(Arrays.equals(c.getOptionValues('m'),new String[]{"x","y"})&&c.getArgList().equals(Arrays.asList("tail")),"unlimited and terminator");return "ab|-3|o=null|[x, y]|[tail]";
    }
    static String quote(Boolean mode,boolean inline)throws Exception{
        Options opts=new Options().addOption(Option.builder("n").longOpt("name").hasArg().build());DefaultParser p=DefaultParser.builder().setStripLeadingAndTrailingQuotes(mode).build();return p.parse(opts,inline?new String[]{"--name=\"text\""}:new String[]{"-n","\"text\""}).getOptionValue('n');
    }
    static String quoteModes()throws Exception{
        require("\"text\"".equals(quote(null,true))&&"text".equals(quote(null,false)),"default contextual quoting");require("text".equals(quote(true,true))&&"text".equals(quote(true,false)),"true strips");require("\"text\"".equals(quote(false,true))&&"\"text\"".equals(quote(false,false)),"false retains");return "default=quoted,plain|true=plain,plain|false=quoted,quoted";
    }
    static String failureReuse()throws Exception{
        Option n=Option.builder("n").hasArg().build();Options opts=new Options().addOption(n);DefaultParser parser=new DefaultParser();Throwable missing=failure(()->parser.parse(opts,new String[]{"-n"}));require(missing instanceof MissingArgumentException,"first failure");CommandLine later=parser.parse(opts,new String[]{"-n","next"});require("next".equals(later.getOptionValue('n')),"parser resets failed current option");return "MissingArgumentException|next";
    }
    static String errorPayloads()throws Exception{
        Options options=new Options().addOption(Option.builder("a").longOpt("alpha").build()).addOption(Option.builder("b").longOpt("alphabet").build());
        Throwable amb=failure(()->new DefaultParser().parse(options,new String[]{"--al"}));require(amb instanceof AmbiguousOptionException,"ambiguous type");Collection<String>matches=((AmbiguousOptionException)amb).getMatchingOptions();require(matches.contains("alpha")&&matches.contains("alphabet")&&matches.size()==2,"matches payload");
        Throwable unknown=failure(()->new DefaultParser().parse(options,new String[]{"--missing"}));require(unknown instanceof UnrecognizedOptionException&&"--missing".equals(((UnrecognizedOptionException)unknown).getOption()),"unknown token payload");
        Option n=Option.builder("n").hasArg().build();Throwable arg=failure(()->new DefaultParser().parse(new Options().addOption(n),new String[]{"-n"}));require(arg instanceof MissingArgumentException&&((MissingArgumentException)arg).getOption()!=null&&"n".equals(((MissingArgumentException)arg).getOption().getOpt()),"missing argument option payload");return amb.getMessage()+"|"+unknown.getMessage()+"|"+arg.getMessage();
    }
    static String callbackSentinels()throws Exception{
        Throwable[] chosen={null};Converter<Object,Throwable> converter=s->{throw chosen[0];};Option n=Option.builder("n").hasArg().converter(converter).build();n.getValuesList().add("v");CommandLine c=CommandLine.builder().addOption(n).build();
        ParseException parse=new ParseException("existing");chosen[0]=parse;require(failure(()->c.getParsedOptionValue(n))==parse,"converter existing ParseException identity");UnsupportedOperationException unsupported=new UnsupportedOperationException("uoe");chosen[0]=unsupported;require(failure(()->c.getParsedOptionValue(n))==unsupported,"converter UOE rethrown");AssertionError error=new AssertionError("error");chosen[0]=error;Throwable wrapped=failure(()->c.getParsedOptionValue(n));require(wrapped instanceof ParseException&&wrapped.getCause()==error,"converter Error cause retained");return "sameParse|sameUOE|sameErrorCause";
    }
    static String retainedConverter()throws Exception{
        int[]delta={1},calls={0};Converter<Integer,RuntimeException> c=s->{calls[0]++;return Integer.valueOf(s)+delta[0];};Option n=Option.builder("n").hasArg().converter(c).build();CommandLine line=new DefaultParser().parse(new Options().addOption(n),new String[]{"-n","7"});require(calls[0]==0,"no eager conversion");Integer a=line.getParsedOptionValue(n);delta[0]=5;Integer b=line.getParsedOptionValue(n);require(a==8&&b==12&&calls[0]==2,"retained capture and repeated access");return "8|12|2";
    }
    static String deprecatedReentry(){
        Option old=Option.builder("o").deprecated().build(),plain=new Option("p","P");CommandLine[]line={null};int[]calls={0};boolean[]same={false};IllegalStateException sentinel=new IllegalStateException("deprecated-sentinel");
        line[0]=CommandLine.builder().addOption(old).addOption(plain).setDeprecatedHandler(o->{calls[0]++;same[0]=o==old;require(line[0].hasOption(plain),"callback reenters distinct plain lookup");throw sentinel;}).build();
        require(failure(()->line[0].hasOption(old))==sentinel&&failure(()->line[0].hasOption(old))==sentinel,"handler failures escape same");require(calls[0]==2&&same[0],"retained actual Option and repeat afterthrow");return "sameOption|sameThrow|2|reentered";
    }
    static String mapFallback()throws Throwable{
        TypeHandler h=new TypeHandler(new HashMap<Class<?>,Converter<?,? extends Throwable>>());Converter<?,?> c=h.getConverter(Product.class);require(c==Converter.DEFAULT,"fallback exact converter identity");String value=new String("unchanged");require(c.apply(value)==value,"default same String identity");return "sameDefault|sameString";
    }
    static String numericCharacter()throws Exception{
        require(TypeHandler.<Byte>createValue("127",Byte.class)==127&&TypeHandler.<Short>createValue("-32768",Short.class)==-32768,"numeric boundaries");Throwable overflow=failure(()->TypeHandler.createValue("128",Byte.class));require(overflow instanceof ParseException&&overflow.getCause()instanceof NumberFormatException,"overflow wrapped");Throwable empty=failure(()->TypeHandler.createValue("",Character.class));require(empty instanceof ParseException&&empty.getCause()instanceof StringIndexOutOfBoundsException,"empty Character cause");return "127|-32768|NumberFormatException|StringIndexOutOfBoundsException";
    }
    static String filePathOpen()throws Exception{
        String root=System.getProperty("java.io.tmpdir");Path f=Paths.get(root,"cli-boundary-input.bin");
        File file=TypeHandler.createValue(f.toString(),File.class);Path path=TypeHandler.createValue(f.toString(),Path.class);require(file.toPath().equals(f)&&path.equals(f),"File/Path conversion");try(FileInputStream in=TypeHandler.openFile(f.toString())){require(in.read()==65&&in.read()==0&&in.read()==-1,"actual opened bytes");}
        String missing=Paths.get(root,"does-not-exist.bin").toString();Throwable t=failure(()->TypeHandler.openFile(missing));require(t instanceof ParseException&&t.getCause()instanceof FileNotFoundException&&t.getCause().getMessage().contains(missing),"missing file wrapped with actualpath");return "sameFilePath|65,0,EOF|FileNotFoundException";
    }
    static String dateUTC()throws Exception{
        Date date=TypeHandler.createValue("Thu Jan 01 00:00:00 UTC 1970",Date.class);require(date.getTime()==0,"date epoch in recorded locale");Throwable t=failure(()->TypeHandler.createValue("not a date",Date.class));require(t instanceof ParseException&&t.getCause()instanceof java.text.ParseException,"date parser cause");return "0|java.text.ParseException";
    }
    public static final class Product {public Product(){}}
    static int initializations;
    public static final class InitProduct {static{initializations++;}public InitProduct(){}}
    public static final class NoPublicConstructor {private NoPublicConstructor(){}}
    static String reflectionAccess()throws Exception{
        String name="oracle.CliPublicBoundaryOracle$InitProduct";require(initializations==0,"class not yet initialized");Class<?> clazz=TypeHandler.createClass(name);require(initializations==1&&clazz==InitProduct.class,"class initializes exactlyonce");Object a=TypeHandler.createObject(name),b=TypeHandler.createObject(name);require(a!=b&&initializations==1,"newobjects not newclassinit");Throwable t=failure(()->TypeHandler.createObject(NoPublicConstructor.class.getName()));require(t instanceof ParseException&&t.getCause()instanceof NoSuchMethodException,"public constructor lookup failure");return "init1|fresh2|NoSuchMethodException";
    }
    static String helpGroups(){
        OptionGroup group=new OptionGroup().addOption(new Option("a","alpha")).addOption(new Option("b","beta"));group.setRequired(true);Options options=new Options().addOptionGroup(group).addOption(Option.builder("n").hasArg().desc("Unicode Σ first line\nsecond line words").build());StringWriter buffer=new StringWriter();PrintWriter out=new PrintWriter(buffer);new HelpFormatter().printHelp(out,26,"tool","head",options,2,2,"foot",true);out.flush();String result=buffer.toString();require(result.contains("usage: tool")&&result.contains("-a | -b")&&result.contains("Σ")&&result.contains("second")&&result.contains("foot"),"actual requiredgroup/narrow/multiline output");return result;
    }
    static String helpNullAndThrow(){
        HelpFormatter f=new HelpFormatter();StringWriter buffer=new StringWriter();PrintWriter out=new PrintWriter(buffer);f.printHelp(out,40,"tool",null,new Options(),2,2,null,false);out.flush();require(buffer.toString().equals("usage: tool"+System.lineSeparator()+System.lineSeparator()),"null header/footer emptyoptions");Options options=new Options().addOption("a","A").addOption("b","B");IllegalStateException sentinel=new IllegalStateException("comparator-sentinel");f.setOptionComparator((a,b)->{throw sentinel;});require(failure(()->f.printUsage(out,40,"tool",options))==sentinel,"comparator same throwable");return buffer.toString()+"|sameComparatorThrow";
    }
    public static void main(String[]args){
        test("lookup.selectorOverloads",CliPublicBoundaryOracle::selectorOverloads);
        test("lookup.typedSelectorOverloads",CliPublicBoundaryOracle::typedSelectors);
        test("lookup.typedDefaultSelectors",CliPublicBoundaryOracle::typedDefaults);
        test("lookup.groupSupplierBoundaries",CliPublicBoundaryOracle::groupSupplierBoundaries);
        test("values.repeatedSelectors",CliPublicBoundaryOracle::repeatedSelectors);
        test("properties.pairsOddFlag",CliPublicBoundaryOracle::propertiesPairs);
        test("values.snapshotVsList",CliPublicBoundaryOracle::snapshotVsList);
        test("builder.commandLineSharedLists",CliPublicBoundaryOracle::sharedBuilderLists);
        test("parse.groupResetOldCommandLine",CliPublicBoundaryOracle::groupReset);
        test("parse.requiredGroupPayload",CliPublicBoundaryOracle::requiredGroup);
        test("parse.clusterOptionalUnlimited",CliPublicBoundaryOracle::clusterOptionalUnlimited);
        test("parse.quoteModes",CliPublicBoundaryOracle::quoteModes);
        test("parse.failureReuse",CliPublicBoundaryOracle::failureReuse);
        test("errors.payloads",CliPublicBoundaryOracle::errorPayloads);
        test("errors.callbackSentinels",CliPublicBoundaryOracle::callbackSentinels);
        test("callback.retainedConverterMutation",CliPublicBoundaryOracle::retainedConverter);
        test("callback.deprecatedThrowAndReentry",CliPublicBoundaryOracle::deprecatedReentry);
        test("converter.defaultMapFallback",CliPublicBoundaryOracle::mapFallback);
        test("converter.numericCharacterBounds",CliPublicBoundaryOracle::numericCharacter);
        test("converter.filePathOpen",CliPublicBoundaryOracle::filePathOpen);
        test("converter.dateUTC",CliPublicBoundaryOracle::dateUTC);
        test("reflection.initializationAndConstructorAccess",CliPublicBoundaryOracle::reflectionAccess);
        test("help.requiredGroupsNarrowMultiline",CliPublicBoundaryOracle::helpGroups);
        test("help.nullHeadersAndComparatorThrow",CliPublicBoundaryOracle::helpNullAndThrow);
        if(failures!=0)throw new AssertionError("failed cases: "+failures);
    }
}
