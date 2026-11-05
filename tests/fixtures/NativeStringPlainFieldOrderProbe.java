public class NativeStringPlainFieldOrderProbe {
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
    static java.lang.String rhs(boolean fail) {
        rhsCalls++; trace = trace * 10 + 2;
        first.value = "changed"; active = second;
        if (fail) throw new IllegalStateException("rhs");
        return "R";
    }
    static void checked(boolean condition) {
        if (!condition) throw new AssertionError("plain field location");
    }
    public static void main(java.lang.String[] args) {
        first = new Holder("L"); second = new Holder("S"); active = first; reset();
        owner().value = owner().value + rhs(false);
        checked(first.value.equals("LR") && second.value.equals("S") && active == second
            && trace == 112 && ownerCalls == 2 && rhsCalls == 1);
        System.out.println("plain-rebind:" + first.value + ":" + second.value + ":" + trace + ":" + ownerCalls + ":" + rhsCalls);

        first.value = "T"; second.value = "S"; active = first; reset();
        boolean threw = false;
        try { owner().value = owner().value + rhs(true); }
        catch (IllegalStateException expected) { threw = true; }
        checked(threw && first.value.equals("changed") && second.value.equals("S") && active == second
            && trace == 112 && ownerCalls == 2 && rhsCalls == 1);
        System.out.println("plain-throw:" + threw + ":" + first.value + ":" + trace + ":" + ownerCalls + ":" + rhsCalls);

        first.value = "N"; active = null; reset();
        boolean nullOwner = false;
        try { owner().value = rhs(false); }
        catch (NullPointerException expected) { nullOwner = true; }
        checked(nullOwner && first.value.equals("changed") && active == second
            && trace == 12 && ownerCalls == 1 && rhsCalls == 1);
        System.out.println("plain-null-owner:" + nullOwner + ":" + first.value + ":" + trace + ":" + ownerCalls + ":" + rhsCalls);
    }
}
