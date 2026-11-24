import java.util.ArrayList;
import java.util.List;

// Independent Java fixture for the low-level JVM field API. These Java bodies
// are test observations, not substitutes for translated SOURCE algorithms.
class FieldParent {
    public int argCount = 101;
    public int parentOnly = 313;
    public String description = new String(new char[] { 'P', '\udfff', 'Q' });
}

public class FieldProbe extends FieldParent {
    public static class MetadataOnly {
        static { System.setProperty("java2rust.jvm.field.metadata.initialized", "yes"); }
        public int count;
        public MetadataOnly() {}
    }

    public interface Converter<T, E extends Throwable> {
        T apply(String input) throws E;
    }

    public int argCount = -1;
    public boolean optionalArg;
    public char valueSeparator = '\ud800';
    public String description;
    public String alias;
    public final String option;
    public final Thread thread = Thread.currentThread();
    public Class<?> type = String.class;
    public List<Object> values = new ArrayList<>();
    public Converter<String, RuntimeException> converter = input -> input;
    public Object plain = new Object();

    public FieldProbe() {
        description = new String(new char[] { 'A', '\ud800', 'B' });
        alias = description;
        option = description;
    }

    public int observeChildCount() { return argCount; }
    public int observeParentCount() { return super.argCount; }
    public String observeChildDescription() { return description; }
    public String observeParentDescription() { return super.description; }

    public void assertMetadataUninitialized() {
        check(System.getProperty("java2rust.jvm.field.metadata.initialized") == null, "field metadata initialized owner");
    }

    public void assertMetadataInitialized() {
        check("yes".equals(System.getProperty("java2rust.jvm.field.metadata.initialized")), "constructor did not initialize owner");
    }

    public void mutateFromJava() {
        argCount = 37;
        optionalArg = true;
        valueSeparator = '\udfff';
        description = new String(new char[] { 'X', '\udfff', 'Y' });
        alias = description;
        super.argCount = 73;
        super.description = new String(new char[] { 'R', '\ud800', 'S' });
        values.add(option);
        type = FieldProbe.class;
    }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }

    public static void main(String[] args) throws Exception {
        System.clearProperty("java2rust.jvm.field.metadata.initialized");
        FieldProbe probe = new FieldProbe();
        Class<?> metadata = Class.forName("FieldProbe$MetadataOnly", false, FieldProbe.class.getClassLoader());
        metadata.getDeclaredField("count");
        probe.assertMetadataUninitialized();
        metadata.getConstructor().newInstance();
        probe.assertMetadataInitialized();
        FieldParent parent = probe;
        String retained = probe.option;
        check(probe.thread == Thread.currentThread(), "actual Java thread owner");
        check(probe.argCount == -1 && !probe.optionalArg && probe.valueSeparator == '\ud800', "primitive defaults");
        check(parent.argCount == 101 && parent.parentOnly == 313
            && probe.observeChildCount() == -1 && probe.observeParentCount() == 101, "hidden primitive fields");
        check(probe.description == probe.alias && probe.alias == probe.option, "retained String aliases");
        check(probe.description.length() == 3 && probe.description.charAt(1) == '\ud800', "child UTF16");
        check(parent.description != probe.description && parent.description.charAt(1) == '\udfff', "hidden reference fields");
        check(probe.observeChildDescription() == probe.description && probe.observeParentDescription() == parent.description, "Java reference observers");
        check(java.lang.reflect.Modifier.isFinal(FieldProbe.class.getField("option").getModifiers()), "actual final field metadata");
        check(probe.type == String.class && probe.values.isEmpty() && probe.converter.apply(retained) == retained, "typed reference defaults");
        check(probe.plain.getClass() == Object.class && !(probe.plain instanceof List)
            && !(probe.plain instanceof Class) && !(probe.plain instanceof Converter) && !(probe.plain instanceof String), "wrong-type witnesses");
        FieldProbe second = new FieldProbe();
        check(second.thread == probe.thread, "same Java thread across constructions");
        check(second != probe && second.option != retained && second.option.equals(retained)
            && second.values != probe.values && second.plain != probe.plain, "fresh owners");
        probe.mutateFromJava();
        check(probe.argCount == 37 && parent.argCount == 73 && probe.optionalArg && probe.valueSeparator == '\udfff', "Java primitive mutation");
        check(probe.description == probe.alias && probe.description != retained && probe.description.charAt(1) == '\udfff', "Java String rebind");
        check(parent.description != probe.description && parent.description.charAt(1) == '\ud800', "independent parent reference mutation");
        check(probe.option == retained && retained.charAt(1) == '\ud800', "final retained alias");
        check(probe.values.size() == 1 && probe.values.get(0) == retained && probe.type == FieldProbe.class, "Java typed reference mutation");
        check(probe.converter.apply(probe.alias) == probe.alias && second.argCount == -1 && second.values.isEmpty(), "retained callback and separate receiver");
        System.out.println("defaults=-1,false,d800;parent=101;utf16=0041,d800,0042;aliases=true;final=true;typed=true;fresh=true");
        System.out.println("javaMutation=37,true,dfff;parent=73;childAlias=true;parentDistinct=true;finalRetained=true;listAlias=true;class=true");
    }
}
