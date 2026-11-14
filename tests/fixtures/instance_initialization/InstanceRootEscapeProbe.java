public class InstanceRootEscapeProbe {
    static Constructed saved;
    static int defaultSeen;
    static class Constructed {
        int first;
        { saved = this; defaultSeen = read(); }
        int later = 7;
        { first = 9; }
        int read() { return later; }
        Constructed() { first += 1; }
    }
    public static int run() {
        Constructed value = new Constructed();
        if (value != saved || defaultSeen != 0 || saved.first != 10 || saved.later != 7) return 1;
        saved.first = 12;
        if (value.first != 12) return 2;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
