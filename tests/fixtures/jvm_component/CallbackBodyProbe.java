public class CallbackBodyProbe extends CallbackFieldDerived {
    public static final int OUTER_CONSTANT = 71;
    private static final Class<?> DEFAULT_TYPE = String.class;
    public static int marks;
    public static int qualifierCalls;
    public static int rhsCalls;
    private final Object kept;
    private int value = 7;
    private char[] units = {'a', 'b'};
    private final java.util.List<String> items = new java.util.ArrayList<>();

    public CallbackBodyProbe(int value) { this.kept = this; value++; this.value = value; }
    public int get() { return value; }
    public java.util.List<String> getItems() { return items; }
    public int countItems() { return items.size(); }
    public boolean putItem(String value) { return items.add(value); }
    public boolean emptyItems() { return items.isEmpty(); }
    public boolean hasItem(Object value) { return items.contains(value); }
    public void clearItems() { items.clear(); }
    private static String textArgument(String value) { rhsCalls = rhsCalls + 1; return value; }
    public static boolean putOn(java.util.List<String> target, String value) { return target.add(textArgument(value)); }
    public void set(int value) { this.value = value; }
    public char first() { return units[0]; }
    public void write(char unit) { units[0] = unit; }
    public char[] getUnits() { return units; }
    public int sum() {
        int total = value;
        for (char unit : units) { total += unit; }
        return total;
    }
    public int shift(int distance) {
        int result = value;
        result >>>= distance;
        return result;
    }
    public boolean truth() { value = value + 1; return true; }
    public boolean orLazy(boolean left, CallbackBodyProbe right) { return left || right.truth(); }
    public boolean andLazy(boolean left, CallbackBodyProbe right) { return left && right.truth(); }
    private static boolean mixed(char[] chars, char unit) { return chars[0] == unit; }
    public boolean classified(char unit) { return Character.isJavaIdentifierPart(unit) || mixed(units, unit); }
    public boolean guarded(char unit) { return Character.isJavaIdentifierPart(unit) && mixed(units, unit); }
    public String formatted(char first, char second) { return String.format("%s:%s", first, second); }
    public int parsedPlus(String input, int right) { return Integer.parseInt(input) + right; }
    public String label() { return "callback"; }
    public String maybe(boolean present) {
        if (present) { return label(); }
        return null;
    }
    public Object choose(boolean first, Object left, Object right) { return first ? left : right; }
    public Object chooseNull(boolean present, Object value) { return present ? value : null; }
    public String chooseLabel(boolean direct, CallbackBodyProbe other) { return direct ? label() : other.label(); }
    private static Class<?> passType(Class<?> type) { return type; }
    public static Class<?> defaultType(Class<?> type) { return type != null ? passType(type) : DEFAULT_TYPE; }
    public static Class<?> nullType() { return passType(null); }
    private static char keepUnit(char value) { return value; }
    public char unitChoice(boolean c, char value) { return c ? value : 1; }
    public char unitArgument(boolean c, char value) { return keepUnit(c ? value : 1); }
    public char unitPair(boolean c, char x, char y) { return keepUnit(c ? x : y); }
    public int unitWiden(boolean c, char value) { return c ? value : -1; }

    public void check(boolean invalid) {
        if (invalid) { throw new IllegalArgumentException("invalid"); }
    }

    public String collisionAlias() { String ReadPos = "A"; String read_pos = "B"; ReadPos = "C"; return ReadPos; }
    public Object getKept() { return kept; }
    public int readHidden(CallbackFieldBase target) { return target.hidden; }
    public int readDerivedHidden(CallbackFieldDerived target) { return target.hidden; }
    public int readInherited(CallbackFieldDerived target) { return target.inherited; }
    public void writeHidden(CallbackFieldBase target, int next) { target.hidden = next; }
    public void writeDerivedHidden(CallbackFieldDerived target, int next) { target.hidden = next; }
    public Object transfer(CallbackFieldBase target, Object value) {
        Object local = value;
        local = value;
        value = local;
        target.alias = value;
        return local;
    }
    public Object baseAlias(CallbackFieldBase target) { return target.alias; }
    public Object derivedAlias(CallbackFieldDerived target) { return target.alias; }
    public static int mark(int tag) { marks = marks * 10 + tag; return tag; }
    public void resetMarks() { marks = 0; }
    private CallbackConstantOwner constantQualifier(CallbackConstantOwner target) {
        qualifierCalls = qualifierCalls + 1;
        return target;
    }
    private CallbackFieldBase baseQualifier(CallbackFieldBase target) {
        qualifierCalls = qualifierCalls + 1;
        return target;
    }
    public int staticConstant(CallbackConstantOwner target) { return constantQualifier(target).FOLDED; }
    public String constantText(CallbackConstantOwner target) { return constantQualifier(target).TEXT; }
    public int instanceConstant(CallbackFieldBase target) { return baseQualifier(target).INSTANCE_CONSTANT; }
    public int outerConstant() { return ConstantReader.readOuter(); }
    public int staticThroughChild() { return CallbackStaticChild.live; }
    private int rhs() { rhsCalls = rhsCalls + 1; return 37; }
    public void plainStore(CallbackFieldBase target) { target.hidden = rhs(); }
    public void compoundStore(CallbackFieldBase target) { target.hidden += rhs(); }
    public static class ConstantReader {
        public ConstantReader() {}
        public static int readOuter() { return OUTER_CONSTANT; }
    }
}
class CallbackFieldBase {
    public int hidden = 10;
    public int inherited = 20;
    public Object alias;
    public final int INSTANCE_CONSTANT = 29;
    public CallbackFieldBase() {}
}
class CallbackFieldDerived extends CallbackFieldBase {
    public int hidden = 30;
    public Object alias;
    public CallbackFieldDerived() { super(); }
}
class CallbackConstantOwner {
    public static final int FOLDED = 41;
    public static final String TEXT = "A\ud800B";
    static { CallbackBodyProbe.mark(8); }
    public CallbackConstantOwner() {}
}
class CallbackStaticOwner {
    public static int live = CallbackBodyProbe.mark(5);
    static { CallbackBodyProbe.mark(6); }
    public CallbackStaticOwner() {}
}
class CallbackStaticChild extends CallbackStaticOwner {
    static { CallbackBodyProbe.mark(7); }
    public CallbackStaticChild() { super(); }
}
