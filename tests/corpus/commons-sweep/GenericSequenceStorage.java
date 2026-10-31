import java.util.regex.*;
class GenericSequenceStorage {
    static class Leaf { int value; int next() { return ++value; } }
    static class Holder {
        Sequence<int[]> value; CharSequence exposed;
        Holder(Sequence<int[]> input) { value = input; CharSequence alias = input; exposed = alias; }
        CharSequence read() { CharSequence alias = value; return alias; }
    }
    static class Sequence<T> implements CharSequence {
        T token; String value = "a"; int reads;
        Sequence(T token) { this.token = token; }
        public int length() { return value.length(); }
        public char charAt(int index) { reads++; return value.charAt(index); }
        public CharSequence subSequence(int a, int b) { return value.subSequence(a,b); }
    }
    static Matcher GLOBAL;
    static Matcher keep(CharSequence input) { return Pattern.compile(".").matcher(input); }
    static void publish(Sequence<int[]> input) { GLOBAL = keep(input); }
    static Sequence<int[]> create(int[] input) { return new Sequence<int[]>(input); }
    static Sequence<Leaf> createLeaf(Leaf input) { return new Sequence<Leaf>(input); }
    static CharSequence eraseReturn(Sequence<int[]> input) { return input; }
    static CharSequence eraseLocal(Sequence<int[]> input) { CharSequence alias = input; return alias; }
    static CharSequence eraseCall(Sequence<int[]> input) { return eraseReturn(input); }
}
