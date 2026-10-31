class IntStream {
    int value;
    static int generate(int input) { return input + 11; }
    IntStream limit(int amount) { value += amount; return this; }
    IntStream sequential() { return this; }
    int count() { return value; }
    void close() { value += 100; }
}
public class PrimitiveStreamSourceShadowProbe {
    public static int run() {
        IntStream source = new IntStream();
        if (IntStream.generate(4) != 15) return 1;
        int amount = 3;
        if (source.limit(amount) != source || source.count() != 3) return 2;
        if (source.sequential() != source) return 3;
        source.close();
        if (source.count() != 103) return 4;
        int[] nativeValues = java.util.stream.IntStream.generate(() -> 7).limit(2).toArray();
        if (nativeValues.length != 2 || nativeValues[0] != 7 || nativeValues[1] != 7) return 5;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
