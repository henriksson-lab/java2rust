public class NativeObjectSuperTextProbe {
    interface Textual { String toString(); }
    static class Basic implements Textual {
        @Override public String toString() { return super.toString(); }
        String again() { return toString(); }
    }
    static class Mutable {
        int calls;
        int hashBody() { calls++; return -7; }
        @Override public int hashCode() { return hashBody(); }
        @Override public String toString() { return super.toString(); }
    }
    static class Parent {
        @Override public String toString() { return super.toString(); }
    }
    static class Child extends Parent {
        @Override public int hashCode() { return -1; }
    }
    static class NamedParent {
        @Override public String toString() { return "parent"; }
    }
    static class NamedChild extends NamedParent {
        @Override public String toString() { return super.toString() + "/child"; }
    }
    static class Throwing {
        @Override public int hashCode() { throw new IllegalStateException("hash-failure"); }
        @Override public String toString() { return super.toString(); }
    }
    static class AtBirth {
        String initial;
        AtBirth() { initial = super.toString(); }
        @Override public String toString() { return super.toString(); }
    }
    static class FieldBirth {
        String initial = super.toString();
        @Override public String toString() { return super.toString(); }
    }
    static class Snake {
        String to_string() { return "ordinary-java-name"; }
        int hash_code() { return 7; }
        @Override public String toString() { return super.toString(); }
    }
    static class BothHashes {
        int hash_code() { return 99; }
        @Override public int hashCode() { return 17; }
        @Override public String toString() { return super.toString(); }
    }
    public static int run() {
        Basic first = new Basic();
        Basic same = first;
        Basic other = new Basic();
        String expected = "NativeObjectSuperTextProbe$Basic@" + Integer.toHexString(System.identityHashCode(first));
        if (!first.toString().equals(expected) || !same.again().equals(expected)) return 1;
        if (other == first) return 2;
        Object erased = first;
        if (!erased.toString().equals(expected)) return 3;
        Textual port = first;
        if (!port.toString().equals(expected)) return 4;
        Mutable mutable = new Mutable();
        if (!mutable.toString().equals("NativeObjectSuperTextProbe$Mutable@fffffff9")) return 5;
        if (mutable.calls != 1) return 6;
        if (!mutable.toString().endsWith("@fffffff9") || mutable.calls != 2) return 7;
        Child child = new Child();
        Parent parent = child;
        if (!child.toString().equals("NativeObjectSuperTextProbe$Child@ffffffff")) return 8;
        if (!parent.toString().equals("NativeObjectSuperTextProbe$Child@ffffffff")) return 9;
        if (!new NamedChild().toString().equals("parent/child")) return 10;
        try { new Throwing().toString(); return 11; }
        catch (IllegalStateException expectedFailure) {
            if (!expectedFailure.getMessage().equals("hash-failure")) return 12;
        }
        AtBirth birth = new AtBirth();
        String birthExpected = "NativeObjectSuperTextProbe$AtBirth@" + Integer.toHexString(System.identityHashCode(birth));
        if (!birth.initial.equals(birthExpected) || !birth.toString().equals(birthExpected)) return 13;
        FieldBirth fieldBirth = new FieldBirth();
        String fieldExpected = "NativeObjectSuperTextProbe$FieldBirth@" + Integer.toHexString(System.identityHashCode(fieldBirth));
        if (!fieldBirth.initial.equals(fieldExpected) || !fieldBirth.toString().equals(fieldExpected)) return 14;
        Snake snake = new Snake();
        if (!snake.to_string().equals("ordinary-java-name")) return 15;
        if (!snake.toString().equals("NativeObjectSuperTextProbe$Snake@" + Integer.toHexString(System.identityHashCode(snake)))) return 16;
        if (snake.hash_code() != 7) return 17;
        BothHashes both = new BothHashes();
        if (both.hash_code() != 99 || !both.toString().equals("NativeObjectSuperTextProbe$BothHashes@11")) return 18;
        return 0;
    }
    public static void main(String[] args) {
        int code = run();
        if (code != 0) throw new AssertionError(code);
        System.out.println(0);
    }
}
