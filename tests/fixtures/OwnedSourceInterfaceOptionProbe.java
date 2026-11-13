class OwnedSourceInterfaceOptionProbe {
    interface Data { int number(); }
    static final class Payload implements Data {
        int value;
        Payload(int value) { this.value = value; }
        public int number() { return value; }
        void set(int value) { this.value = value; }
    }
    static Data stored;
    static void write(Data value) { stored = value; }
    static int run() {
        Payload source = new Payload(7);
        write(source);
        source.set(9);
        if (stored.number() != 9 || source.number() != 9) return 1;
        write(new Payload(11));
        if (stored.number() != 11 || source.number() != 9) return 2;
        write(null);
        if (stored != null || source.number() != 9) return 3;
        write(source);
        source.set(13);
        if (stored.number() != 13) return 4;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
