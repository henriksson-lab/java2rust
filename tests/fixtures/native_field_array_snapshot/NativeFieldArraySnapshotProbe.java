public final class NativeFieldArraySnapshotProbe {
    interface Replacement { void run(); }

    static final class Holder {
        byte[] values;
        Holder(byte[] values) { this.values = values; }
    }

    static final class Callback implements Replacement {
        private final Holder holder;
        Callback(Holder holder) { this.holder = holder; }
        public void run() { holder.values = new byte[] {9, 10}; }
    }

    static int reads;
    static Holder source(Holder holder) { reads++; return holder; }
    static void replace(Holder holder) { holder.values = new byte[] {11, 12}; }

    public static int run() {
        byte[] original = new byte[] {1, 2};
        Holder holder = new Holder(original);
        Replacement callback = new Callback(holder);
        byte[] saved = holder.values;
        callback.run();
        saved[0] = 7;
        if (saved != original || original[0] != 7 || holder.values[0] != 9) return 1;
        if (saved[1] != 2 || holder.values[1] != 10) return 2;

        reads = 0;
        byte[] temporaryReceiver = source(holder).values;
        replace(holder);
        temporaryReceiver[0] = 8;
        if (reads != 1 || temporaryReceiver[0] != 8 || holder.values[0] != 11) return 3;
        if (temporaryReceiver[1] != 10 || holder.values[1] != 12) return 4;

        holder.values = null;
        byte[] absent = holder.values;
        callback.run();
        if (absent != null || holder.values == null || holder.values[0] != 9) return 5;
        if (saved != original || original[0] != 7 || temporaryReceiver[0] != 8) return 6;
        return 0;
    }

    public static void main(String[] args) {
        int code = run();
        if (code != 0) throw new AssertionError(code);
        System.out.println(0);
    }
}
