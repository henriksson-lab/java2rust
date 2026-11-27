package concatprobe;

public class StringConcatProbe {
    public int marks;
    public int failAt;
    public RuntimeException failure;

    public String pair(String left, String right) {
        return left + right;
    }
    public String nested(String left, String middle, String right) {
        return (left + middle) + right;
    }
    public String dynamicEmpty(String value) {
        return value + "";
    }
    public String constant() {
        return "a" + "b";
    }
    public String emptyLiteral() {
        return "";
    }
    private String left(String value) {
        marks = marks * 10 + 1;
        if (failAt == 1) throw failure;
        return value;
    }
    private String right(String value) {
        marks = marks * 10 + 2;
        if (failAt == 2) throw failure;
        return value;
    }
    private String next() {
        marks = marks * 10 + 3;
        if (failAt == 3) throw failure;
        return "next";
    }
    private String join(String value, String ignored) {
        return value;
    }
    public String ordered(String a, String b) {
        return join(left(a) + right(b), next());
    }
}
