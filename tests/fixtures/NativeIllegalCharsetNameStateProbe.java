public class NativeIllegalCharsetNameStateProbe {
    static int evaluations;
    static String argument(String value) { evaluations++; return value; }

    static class Derived extends java.nio.charset.IllegalCharsetNameException {
        Derived(String value) { super(value); }
    }

    static String input(java.nio.charset.IllegalCharsetNameException error) {
        return error.getCharsetName();
    }
    static java.nio.charset.IllegalCharsetNameException cast(Derived error) {
        return (java.nio.charset.IllegalCharsetNameException) error;
    }
    static int state(java.nio.charset.IllegalCharsetNameException error, String original) {
        if (input(error) != original) return 1;
        if (original == null) {
            // String.valueOf(Object) supplies the interned literal, while the
            // separate constructor input remains Java null.
            if (error.getMessage() != "null") return 2;
        } else if (error.getMessage() != original) return 3;
        if (error.getCause() != null) return 4;
        Throwable marker = new IllegalStateException("cause marker");
        if (error.initCause(marker) != error || error.getCause() != marker) return 5;
        return 0;
    }
    static int direct(String value) {
        evaluations = 0;
        java.nio.charset.IllegalCharsetNameException error =
            new java.nio.charset.IllegalCharsetNameException(argument(value));
        if (evaluations != 1) return 6;
        if (!error.getClass().getName().equals("java.nio.charset.IllegalCharsetNameException")) return 7;
        return state(error, value);
    }
    static int derived(String value) {
        evaluations = 0;
        Derived error = new Derived(argument(value));
        if (evaluations != 1) return 8;
        if (!error.getClass().getName().equals("NativeIllegalCharsetNameStateProbe$Derived")) return 9;
        if (input((java.nio.charset.IllegalCharsetNameException) error) != value) return 11;
        int result = state(error, value);
        if (result != 0) return result;
        // Mutation through the native superclass view remains visible through
        // the original SOURCE allocation; exporting must not copy its state.
        if (error.getCause() == null) return 10;
        return 0;
    }
    public static int run() {
        if (cast(null) != null) return 12;
        int result = direct(null);
        if (result != 0) return 100 + result;
        result = derived(null);
        if (result != 0) return 200 + result;
        String fresh = new String("bad name");
        result = direct(fresh);
        if (result != 0) return 300 + result;
        result = derived(fresh);
        if (result != 0) return 400 + result;
        String empty = new String("");
        result = direct(empty);
        if (result != 0) return 500 + result;
        result = derived(empty);
        if (result != 0) return 600 + result;
        String units = new String("\ud800!");
        result = direct(units);
        if (result != 0) return 700 + result;
        result = derived(units);
        if (result != 0) return 800 + result;
        evaluations = 0;
        try {
            throw new java.nio.charset.IllegalCharsetNameException(argument(null));
        } catch (java.nio.charset.IllegalCharsetNameException error) {
            if (evaluations != 1) return 906;
            result = state(error, null);
            if (result != 0) return 900 + result;
        }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
