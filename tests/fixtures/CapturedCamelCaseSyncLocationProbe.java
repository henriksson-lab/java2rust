public class CapturedCamelCaseSyncLocationProbe {
    static class Base {
        static class Context { int pos; int readPos; }
        int consume(Context context, int len) {
            context.readPos += len;
            return context.readPos;
        }
        int compound(Context context, int len) {
            return context.readPos += len;
        }
        int reset(Context context) {
            return context.pos = context.readPos = 0;
        }
    }
    static class Derived extends Base {}
    static Base.Context shared;
    public static int run() {
        Base.Context context = new Base.Context();
        Base.Context alias = context;
        shared = context;
        context.pos = 9;
        context.readPos = 3;
        Derived decoder = new Derived();
        if (decoder.consume(context, 2) != 5 || alias.readPos != 5) return 1;
        int assigned = decoder.compound(context, 3);
        if (assigned != 8 || alias.readPos != 8) return 2;
        assigned = decoder.reset(context);
        if (assigned != 0 || alias.pos != 0 || alias.readPos != 0) return 3;
        context.pos = context.readPos = 6;
        if (alias.pos != 6 || alias.readPos != 6) return 4;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(result);
    }
}
