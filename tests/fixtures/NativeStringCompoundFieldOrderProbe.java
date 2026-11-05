public class NativeStringCompoundFieldOrderProbe {
    static class Holder {
        java.lang.String value;
        Holder(java.lang.String initial) { value = initial; }
    }
    static Holder first;
    static Holder second;
    static Holder active;
    static int trace;
    static int ownerCalls;
    static int rhsCalls;
    static void reset() { trace = 0; ownerCalls = 0; rhsCalls = 0; }
    static Holder owner() { ownerCalls++; trace = trace * 10 + 1; return active; }
    static java.lang.String rhs(int mode) {
        rhsCalls++; trace = trace * 10 + 2;
        first.value = "changed";
        if (mode != 1) active = second;
        if (mode == 2) throw new IllegalStateException("rhs");
        return "R";
    }
    static void checked(boolean condition) {
        if (!condition) throw new AssertionError("compound location");
    }
    public static void main(java.lang.String[] args) {
        first = new Holder("L"); second = new Holder("S"); active = first; reset();
        owner().value += rhs(0);
        checked(first.value.equals("LR") && second.value.equals("S") && active == second
            && trace == 12 && ownerCalls == 1 && rhsCalls == 1);
        System.out.println("rebind:" + first.value + ":" + second.value + ":" + trace + ":" + ownerCalls + ":" + rhsCalls);

        first.value = "Q"; second.value = "S"; active = first; reset();
        owner().value += rhs(1);
        checked(first.value.equals("QR") && active == first && trace == 12 && ownerCalls == 1 && rhsCalls == 1);
        System.out.println("same-owner:" + first.value + ":" + trace + ":" + ownerCalls + ":" + rhsCalls);

        first.value = "T"; second.value = "S"; active = first; reset();
        boolean threw = false;
        try { owner().value += rhs(2); }
        catch (IllegalStateException expected) { threw = true; }
        checked(threw && first.value.equals("changed") && second.value.equals("S") && active == second
            && trace == 12 && ownerCalls == 1 && rhsCalls == 1);
        System.out.println("throw:" + threw + ":" + first.value + ":" + trace + ":" + ownerCalls + ":" + rhsCalls);

        first.value = "N"; active = null; reset();
        boolean nullOwner = false;
        try { owner().value += rhs(0); }
        catch (NullPointerException expected) { nullOwner = true; }
        checked(nullOwner && first.value.equals("N") && trace == 1 && ownerCalls == 1 && rhsCalls == 0);
        System.out.println("null-owner:" + nullOwner + ":" + trace + ":" + ownerCalls + ":" + rhsCalls);
    }
}
