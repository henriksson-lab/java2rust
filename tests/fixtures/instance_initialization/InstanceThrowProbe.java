public class InstanceThrowProbe {
    static int trace;
    static boolean fail;
    static RuntimeException marker = new RuntimeException("initializer-marker");
    static class Constructed {
        int first = 1;
        { trace = trace * 10 + 1; if (fail) throw marker; }
        int later = 2;
        { trace = trace * 10 + 2; }
        Constructed() { trace = trace * 10 + 3; }
    }
    static class Implicit { { if (fail) throw marker; } }
    public static int run() {
        trace = 0; fail = true;
        try { new Constructed(); return 1; }
        catch (RuntimeException error) {
            if (error != marker || !error.getMessage().equals("initializer-marker")) return 2;
        }
        if (trace != 1) return 3;
        try { new Implicit(); return 4; }
        catch (RuntimeException error) { if (error != marker) return 5; }
        fail = false; trace = 0;
        Constructed value = new Constructed();
        if (trace != 123 || value.first != 1 || value.later != 2) return 6;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
