public class EnumFieldLocationProbe {
    static void check(int row, boolean value) {
        if (!value) { throw new AssertionError(row); }
        System.out.println(row + ":true");
    }
    static void reset() {
        EnumLocationCounters.trace = 0;
        EnumLocationCounters.owners = 0;
        EnumLocationCounters.rhsCalls = 0;
        EnumLocationCounters.active = EnumLocationCell.FIRST;
        EnumLocationCell.FIRST.number = 3;
        EnumLocationCell.SECOND.number = 100;
        EnumLocationCell.FIRST.text = null;
    }
    static int plain() { return EnumLocationCounters.owner().number = EnumLocationCounters.rhs(); }
    static int compound() { return EnumLocationCounters.owner().number += EnumLocationCounters.rhs(); }
    static int throwing() { return EnumLocationCounters.owner().number += EnumLocationCounters.throwingRhs(); }
    static java.lang.String assignText(java.lang.String value) {
        return EnumLocationCounters.owner().text = value;
    }
    public static int run() {
        reset();
        int plainResult = plain();
        check(1, plainResult == 2 && EnumLocationCell.FIRST.number == 2 &&
                EnumLocationCell.SECOND.number == 100 && EnumLocationCounters.active == EnumLocationCell.SECOND &&
                EnumLocationCounters.trace == 12 && EnumLocationCounters.owners == 1 && EnumLocationCounters.rhsCalls == 1);
        reset();
        int compoundResult = compound();
        check(2, compoundResult == 5 && EnumLocationCell.FIRST.number == 5 &&
                EnumLocationCell.SECOND.number == 100 && EnumLocationCounters.trace == 12 &&
                EnumLocationCounters.owners == 1 && EnumLocationCounters.rhsCalls == 1);
        reset();
        EnumLocationCounters.active = null;
        boolean plainNull = false;
        try { plain(); } catch (NullPointerException expected) { plainNull = true; }
        check(3, plainNull && EnumLocationCounters.trace == 12 && EnumLocationCounters.owners == 1 &&
                EnumLocationCounters.rhsCalls == 1 && EnumLocationCell.FIRST.number == 3);
        reset();
        EnumLocationCounters.active = null;
        boolean compoundNull = false;
        try { compound(); } catch (NullPointerException expected) { compoundNull = true; }
        check(4, compoundNull && EnumLocationCounters.trace == 1 && EnumLocationCounters.owners == 1 &&
                EnumLocationCounters.rhsCalls == 0 && EnumLocationCell.FIRST.number == 3);
        reset();
        boolean thrown = false;
        try { throwing(); } catch (IllegalStateException expected) { thrown = true; }
        check(5, thrown && EnumLocationCounters.trace == 12 && EnumLocationCounters.owners == 1 &&
                EnumLocationCounters.rhsCalls == 1 && EnumLocationCell.FIRST.number == 3);
        reset();
        java.lang.String original = new java.lang.String("enum-header");
        java.lang.String assigned = assignText(original);
        check(6, assigned == original && assigned == EnumLocationCell.FIRST.text &&
                assigned.equals("enum-header") && EnumLocationCounters.owners == 1 && EnumLocationCounters.rhsCalls == 0);
        return 0;
    }
    public static void main(java.lang.String[] args) { run(); }
}
enum EnumLocationCell {
    FIRST(3), SECOND(100);
    int number;
    java.lang.String text;
    EnumLocationCell(int initial) { this.number = initial; this.text = null; }
}
class EnumLocationCounters {
    static int trace;
    static int owners;
    static int rhsCalls;
    static EnumLocationCell active;
    static EnumLocationCell owner() { trace = trace * 10 + 1; owners++; return active; }
    static int rhs() { trace = trace * 10 + 2; rhsCalls++; active = EnumLocationCell.SECOND; return 2; }
    static int throwingRhs() { trace = trace * 10 + 2; rhsCalls++; throw new IllegalStateException(); }
}
