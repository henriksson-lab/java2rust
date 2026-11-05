public class NativeStringClassProbe {
    static int calls;
    static java.lang.String slot;
    static java.lang.String selected(int mode) {
        calls++;
        if (mode == 0) return null;
        if (mode == 1) throw new IllegalStateException("receiver");
        java.lang.String saved = slot;
        slot = null;
        return saved;
    }
    static Class<?> required(java.lang.String value) { return value.getClass(); }
    static <String> Class<?> generic(java.lang.String value) { return value.getClass(); }
    static Class<?> called(int mode) { return selected(mode).getClass(); }
    static Class<?> field() { return slot.getClass(); }
    public static void main(java.lang.String[] args) {
        java.lang.String value = new java.lang.String("fresh");
        System.out.println("required:" + (required(value) == java.lang.String.class
            && required(value).getName().equals("java.lang.String")));
        System.out.println("generic:" + (generic(value) == java.lang.String.class));
        calls = 0;
        slot = value;
        Class<?> observed = called(2);
        System.out.println("called:" + (observed == java.lang.String.class && calls == 1 && slot == null));
        calls = 0;
        boolean nullCaught = false;
        try { called(0); } catch (NullPointerException expected) { nullCaught = true; }
        System.out.println("null:" + (nullCaught && calls == 1));
        calls = 0;
        boolean throwCaught = false;
        try { called(1); } catch (IllegalStateException expected) { throwCaught = true; }
        System.out.println("throw:" + (throwCaught && calls == 1));
        slot = value;
        boolean present = field() == java.lang.String.class;
        slot = null;
        boolean fieldNullCaught = false;
        try { field(); } catch (NullPointerException expected) { fieldNullCaught = true; }
        System.out.println("field:" + (present && fieldNullCaught));
    }
}
