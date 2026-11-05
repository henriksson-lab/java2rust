public class ReferenceIdentityStagingProbe {
    static int trace;
    static int leftReads;
    static int rightCalls;
    static class Holder {
        CharSequence view;
        java.lang.String right;
    }
    static void reset() { trace = 0; leftReads = 0; rightCalls = 0; }
    static CharSequence read(CharSequence value) { leftReads++; trace = trace * 10 + 1; return value; }
    static Holder owner(Holder value) { leftReads++; trace = trace * 10 + 1; return value; }
    static java.lang.String right(java.lang.String value) { rightCalls++; trace = trace * 10 + 2; return value; }
    static java.lang.String replace(Holder value) {
        rightCalls++; trace = trace * 10 + 2;
        value.view = value.right;
        return value.right;
    }
    static java.lang.String replaceThenThrow(Holder value) {
        rightCalls++; trace = trace * 10 + 2;
        value.view = value.right;
        throw new IllegalStateException("rhs");
    }
    static void checked(boolean condition, java.lang.String label) {
        if (!condition) throw new AssertionError(label);
    }
    public static void main(java.lang.String[] args) {
        java.lang.String left = new java.lang.String("same");
        java.lang.String distinct = new java.lang.String("same");
        Holder h = new Holder();
        h.right = distinct;

        CharSequence view = left;
        reset();
        boolean localChanged = read(view) != (view = right(distinct));
        checked(localChanged && view == distinct && left.equals(distinct)
            && trace == 12 && leftReads == 1 && rightCalls == 1, "local assignment");
        System.out.println("local-assignment:" + localChanged + ":" + (view == distinct) + ":" + trace);

        h.view = left;
        reset();
        boolean fieldChanged = owner(h).view != replace(h);
        checked(fieldChanged && h.view == distinct && left.equals(distinct)
            && trace == 12 && leftReads == 1 && rightCalls == 1, "field rebind");
        System.out.println("field-rebind:" + fieldChanged + ":" + (h.view == distinct) + ":" + trace);

        h.view = left;
        h.right = left;
        reset();
        boolean fieldAlias = owner(h).view == replace(h);
        checked(fieldAlias && h.view == left && trace == 12 && leftReads == 1 && rightCalls == 1, "field alias");
        System.out.println("field-alias:" + fieldAlias + ":" + trace);

        h.view = null;
        h.right = distinct;
        reset();
        boolean nullLeft = owner(h).view != replace(h);
        checked(nullLeft && h.view == distinct && trace == 12 && leftReads == 1 && rightCalls == 1, "null left");
        System.out.println("null-left:" + nullLeft + ":" + trace);

        h.view = null;
        h.right = null;
        reset();
        boolean bothNull = owner(h).view == replace(h);
        checked(bothNull && h.view == null && trace == 12 && leftReads == 1 && rightCalls == 1, "both null");
        System.out.println("both-null:" + bothNull + ":" + trace);

        h.view = null;
        h.right = distinct;
        reset();
        boolean threw = false;
        try { boolean unused = owner(h).view == replaceThenThrow(h); }
        catch (IllegalStateException expected) { threw = true; }
        checked(threw && h.view == distinct && trace == 12 && leftReads == 1 && rightCalls == 1, "throwing rhs after null left");
        System.out.println("throw-right:" + threw + ":" + trace);

        reset();
        boolean leftNullOwner = false;
        try { boolean unused = owner(null).view == replace(h); }
        catch (NullPointerException expected) { leftNullOwner = true; }
        checked(leftNullOwner && trace == 1 && leftReads == 1 && rightCalls == 0, "left owner null before rhs");
        System.out.println("null-owner:" + leftNullOwner + ":" + trace);
        System.out.println("identity-staging:ok");
    }
}
