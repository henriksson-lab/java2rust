public final class NativeStringValueOfProbe {
    static int calls;
    static String saved;
    static String read(int mode) throws Exception {
        calls++;
        if (mode == 0) return null;
        if (mode == 2) throw new Exception("selected");
        return saved;
    }

    public static int run() throws Exception {
        calls = 0;
        saved = new String(new char[]{(char) 0xD800, 'x', (char) 0xDC00});
        String result = String.valueOf(read(1));
        if (calls != 1 || result != saved) return 1;
        if (result.length() != 3 || result.charAt(0) != (char) 0xD800
                || result.charAt(1) != 'x' || result.charAt(2) != (char) 0xDC00) return 2;
        String absent = String.valueOf(read(0));
        if (calls != 2 || !absent.equals("null")) return 3;
        boolean caught = false;
        try { String.valueOf(read(2)); }
        catch (Exception failure) { caught = "selected".equals(failure.getMessage()); }
        if (!caught || calls != 3) return 4;
        RuntimeException failure = new RuntimeException(saved);
        String message = String.valueOf(failure.getMessage());
        if (message != saved || message.charAt(0) != (char) 0xD800
                || message.charAt(2) != (char) 0xDC00) return 5;
        RuntimeException empty = new RuntimeException((String) null);
        if (!"null".equals(String.valueOf(empty.getMessage()))) return 6;
        return 0;
    }

    public static void main(String[] args) throws Exception {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(result);
    }
}
