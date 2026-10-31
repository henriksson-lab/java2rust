public class FluentResolverProbe {
    private static class SourceBuilder {
        private int value;
        SourceBuilder append(int digit) { value = value * 10 + digit; return this; }
        int value() { return value; }
    }
    private static int select(SourceBuilder value) { return 41; }
    private static int select(java.lang.StringBuilder value) { return 42; }
    public static int run() {
        java.lang.StringBuilder builder = new java.lang.StringBuilder();
        builder.append("a").append(1).append(true).append('Z').append("b")
            .append(2).append(false).append('Y').append("c").append(3)
            .append(true).append('X').append("d").append(4).append(false)
            .append('W').append("e").append(5).append("!");
        if (!builder.toString().equals("a1trueZb2falseYc3trueXd4falseWe5!")) return 1;
        if (select(builder.append("?")) != 42) return 2;
        SourceBuilder source = new SourceBuilder();
        if (select(source.append(1).append(2)) != 41 || source.value() != 12) return 3;
        if (source.append(3).append(4).value() != 1234) return 4;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
