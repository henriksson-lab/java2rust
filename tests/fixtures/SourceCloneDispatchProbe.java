public class SourceCloneDispatchProbe {
    // A SOURCE interface with this leaf name confers no java.lang.Cloneable membership.
    interface Cloneable {
    }

    static class CustomParent implements java.lang.Cloneable {
        static int calls;

        public java.lang.Object clone() throws CloneNotSupportedException {
            calls++;
            return this;
        }
    }

    static final class CustomChild extends CustomParent {
        java.lang.Object viaSuper() throws CloneNotSupportedException {
            return super.clone();
        }

        java.lang.Object wrongCast() throws CloneNotSupportedException {
            return (Derived) super.clone();
        }
    }

    static class Base implements java.lang.Cloneable {
        int base;

        public java.lang.Object clone() throws CloneNotSupportedException {
            return super.clone();
        }
    }

    static final class Derived extends Base {
        int extra;
    }

    static final class Plain {
        java.lang.Object copy() throws CloneNotSupportedException {
            return super.clone();
        }

        java.lang.Object wrongCast() throws CloneNotSupportedException {
            return (Derived) super.clone();
        }
    }

    static final class FalseCloneable implements Cloneable {
        java.lang.Object copy() throws CloneNotSupportedException {
            return super.clone();
        }
    }

    // The implicit root remains java.lang.Object despite this SOURCE declaration's name.
    static final class Object implements java.lang.Cloneable {
        int value;

        public java.lang.Object clone() throws CloneNotSupportedException {
            return super.clone();
        }
    }

    public static int run() throws CloneNotSupportedException {
        CustomParent.calls = 0;
        CustomChild custom = new CustomChild();
        if (custom.viaSuper() != custom || CustomParent.calls != 1) return 1;
        try {
            custom.wrongCast();
            return 10;
        } catch (ClassCastException expected) {
            if (CustomParent.calls != 2) return 11;
        }

        Derived original = new Derived();
        original.base = 31;
        original.extra = 47;
        Base view = original;
        java.lang.Object result = view.clone();
        if (result == original || !(result instanceof Derived)) return 2;
        Derived copied = (Derived) result;
        if (copied.base != 31 || copied.extra != 47) return 3;
        copied.base = 59;
        copied.extra = 61;
        if (original.base != 31 || original.extra != 47 || view.base != 31) return 4;

        try {
            new Plain().copy();
            return 5;
        } catch (CloneNotSupportedException expected) {
            if (!expected.getMessage().equals(Plain.class.getName())) return 13;
            // A protected native clone call is legal, but the allocation is not Cloneable.
        }
        try {
            new Plain().wrongCast();
            return 12;
        } catch (CloneNotSupportedException expected) {
            // Native clone fails before the unrelated cast can throw ClassCastException.
        }
        try {
            new FalseCloneable().copy();
            return 6;
        } catch (CloneNotSupportedException expected) {
            if (!expected.getMessage().equals(FalseCloneable.class.getName())) return 14;
            // The SOURCE interface with the same simple name must not change the result.
        }
        Object named = new Object();
        named.value = 71;
        java.lang.Object namedResult = named.clone();
        if (namedResult == named || !(namedResult instanceof Object)) return 7;
        Object namedCopy = (Object) namedResult;
        if (namedCopy.value != 71) return 8;
        namedCopy.value = 73;
        if (named.value != 71) return 9;
        return 0;
    }

    public static void main(String[] args) throws CloneNotSupportedException {
        System.out.println(run());
    }
}
