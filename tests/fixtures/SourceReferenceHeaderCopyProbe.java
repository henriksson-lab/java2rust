public class SourceReferenceHeaderCopyProbe {
    static class Cell {
        int state;
        Cell(int value) { state = value; }
        Cell touch() { state++; return this; }
        int read() { return state; }
    }
    // This type has no factory/parameter/return use: its actual Rust parent
    // must remain an owned stack value for the first reference-copy case.
    static class OwnedHolder { Cell value; }
    // Receiver lifetime/null tests deliberately use a different Java type.
    static class Receiver { Cell value; }
    static int visits;
    static Cell pass(Cell value) { return value; }
    static Receiver receiver() {
        visits++;
        Receiver receiver = new Receiver();
        receiver.value = new Cell(9);
        return receiver;
    }
    static Receiver nullReceiver() { visits++; return null; }
    static int run() {
        OwnedHolder holder = new OwnedHolder();
        Cell source = new Cell(7);
        holder.value = source;
        Cell direct = pass(holder.value);
        if (direct != source) return 1;
        if (direct.touch() != source || source.read() != 8) return 2;
        if (holder.value != source) return 3;
        holder.value = null;
        if (pass(holder.value) != null) return 4;
        Cell required = new Cell(11);
        holder.value = required;
        if (pass(holder.value) != required) return 5;
        Cell produced = pass(receiver().value);
        if (visits != 1 || produced.read() != 9) return 6;
        try {
            pass(nullReceiver().value);
            return 7;
        } catch (NullPointerException expected) {
            if (visits != 2) return 8;
        }
        if (source.read() != 8 || direct.read() != 8) return 9;
        return 0;
    }
    public static void main(java.lang.String[] args) { System.out.println(run()); }
}
