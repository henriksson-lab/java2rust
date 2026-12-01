public final class NativeSourceInterfaceArrayIdentityProbe {
    interface View { int value(); void touch(); }
    static final class Node implements View {
        int number;
        Node(int number) { this.number = number; }
        public int value() { return number; }
        public void touch() { number++; }
        public boolean equals(Object other) { equalsCalls++; return true; }
    }
    static View[] values;
    static int leftCalls;
    static int indexCalls;
    static int rightCalls;
    static int equalsCalls;
    static void check(boolean ok) { if (!ok) throw new AssertionError(); }
    static View[] arrayOnce() { leftCalls++; return values; }
    static int indexOnce() { indexCalls++; return 0; }
    static Node replaceRight(Node original) {
        rightCalls++;
        values[0] = new Node(99);
        return original;
    }
    public static int run() {
        Node first = new Node(7);
        Node second = new Node(7);
        View alias = first;
        alias.touch();
        check(first.value() == 8);
        View[] array = new View[3];
        values = array;
        array[0] = alias;
        array[1] = first;
        check(array[0] == first);
        check(array[0] == array[1]);
        check(array[0] != second);
        check(array[2] == null);
        array[1] = null;
        check(array[1] == array[2]);
        check(array[0] != array[1]);
        array[1] = first;
        check(arrayOnce()[indexOnce()] == replaceRight(first));
        check(leftCalls == 1 && indexCalls == 1 && rightCalls == 1);
        check(array[0] != first && array[1] == first);
        boolean caught = false;
        try { check(arrayOnce()[9] == replaceRight(first)); }
        catch (ArrayIndexOutOfBoundsException expected) { caught = true; }
        check(caught && leftCalls == 2 && indexCalls == 1 && rightCalls == 1);
        values = null;
        caught = false;
        try { check(arrayOnce()[indexOnce()] == replaceRight(first)); }
        catch (NullPointerException expected) { caught = true; }
        check(caught && leftCalls == 3 && indexCalls == 2 && rightCalls == 1);
        check(equalsCalls == 0);
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
