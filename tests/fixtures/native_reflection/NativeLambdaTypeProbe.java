import java.util.Date;

public final class NativeLambdaTypeProbe {
    interface Action { void run() throws Exception; }
    public static final class NoPublic { private NoPublic() {} }
    private static int checks;

    private static void check(boolean condition) {
        if (!condition) throw new IllegalStateException("class literal identity");
        checks++;
    }

    public static int run() throws Exception {
        checks = 0;
        Action bytes = () -> check(Byte.class == Byte.class
                && "java.lang.Byte".equals(Byte.class.getName()));
        Action characters = () -> check(Character.class == Character.class
                && "java.lang.Character".equals(Character.class.getName()));
        Action dates = () -> check(Date.class == Date.class
                && "java.util.Date".equals(Date.class.getName()));
        Action nestedName = () -> check("NativeLambdaTypeProbe$NoPublic".equals(NoPublic.class.getName()));
        Action block = () -> {
            check(Byte.class == Byte.class);
            check("java.util.Date".equals(Date.class.getName()));
        };
        bytes.run();
        characters.run();
        dates.run();
        nestedName.run();
        block.run();
        if (checks != 6) return 1;

        Action missingConstructor = () -> NoPublic.class.getConstructor();
        boolean absent = false;
        try { missingConstructor.run(); }
        catch (NoSuchMethodException expected) { absent = true; }
        if (!absent || checks != 6) return 2;
        return 0;
    }

    public static void main(String[] args) throws Exception {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
