interface CompletedRecoveryFunction<T,E extends Throwable> {
    CompletedRecoveryFunction<String,RuntimeException> DEFAULT = text -> text;
    T apply(String text) throws E;
}
class InitializedRecoveryHolder {
    static int ready = 1;
    CompletedRecoveryFunction<String,RuntimeException> get(boolean fail) {
        if (fail) throw new IllegalArgumentException("body");
        if (ready < 0) return null;
        return CompletedRecoveryFunction.DEFAULT;
    }
}
public class CompletedRecoveryEntry {
    public static int run() {
        CompletedRecoveryFunction<String,RuntimeException> converter = CompletedRecoveryFunction.DEFAULT;
        converter = new InitializedRecoveryHolder().get(false);
        if (converter != CompletedRecoveryFunction.DEFAULT) return 1;
        String input = new String("retained");
        if (converter.apply(input) != input) return 2;
        try { converter = new InitializedRecoveryHolder().get(true); return 3; }
        catch (IllegalArgumentException expected) { }
        return converter == CompletedRecoveryFunction.DEFAULT ? 0 : 4;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
