public class StaticReferenceIdentityStagingProbe {
    static CharSequence view;
    static java.lang.String replacement;
    static int trace;
    static int reads;
    static int writes;
    static void reset() { trace = 0; reads = 0; writes = 0; }
    static CharSequence read() { reads++; trace = trace * 10 + 1; return view; }
    static java.lang.String replace() {
        writes++; trace = trace * 10 + 2;
        view = replacement;
        return replacement;
    }
    static java.lang.String replaceThenThrow() {
        writes++; trace = trace * 10 + 2;
        view = replacement;
        throw new IllegalStateException("rhs");
    }
    static void checked(boolean condition, java.lang.String label) { if (!condition) throw new AssertionError(label); }
    public static void main(java.lang.String[] args) {
        java.lang.String initial = new java.lang.String("static");
        java.lang.String distinct = new java.lang.String("static");
        view = initial; replacement = distinct;
        reset();
        boolean changed = read() != replace();
        checked(changed && view == distinct && initial.equals(distinct) && trace == 12 && reads == 1 && writes == 1, "static rebind");
        System.out.println("static-rebind:" + changed + ":" + trace);
        view = initial; replacement = initial;
        reset();
        boolean alias = read() == replace();
        checked(alias && view == initial && trace == 12 && reads == 1 && writes == 1, "static alias");
        System.out.println("static-alias:" + alias + ":" + trace);
        view = null; replacement = distinct;
        reset();
        boolean nullLeft = read() != replace();
        checked(nullLeft && trace == 12 && reads == 1 && writes == 1, "static null left");
        System.out.println("static-null:" + nullLeft + ":" + trace);
        view = null; replacement = distinct;
        reset();
        boolean threw = false;
        try { boolean unused = read() == replaceThenThrow(); }
        catch (IllegalStateException expected) { threw = true; }
        checked(threw && view == distinct && trace == 12 && reads == 1 && writes == 1, "static throw");
        System.out.println("static-throw:" + threw + ":" + trace);
        System.out.println("static-identity-staging:ok");
    }
}
