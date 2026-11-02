class UpdateExpressionOrderProbe {
    static class Holder {
        long value;
        Holder(long value) { this.value = value; }
    }
    static Holder chosen;
    static long[] numbers;
    static int trace;
    static int receiverCalls;
    static int arrayCalls;
    static int indexCalls;

    static Holder receiver() {
        receiverCalls++;
        trace = trace * 10 + 1;
        return chosen;
    }
    static long[] array() {
        arrayCalls++;
        trace = trace * 10 + 2;
        return numbers;
    }
    static int index() {
        indexCalls++;
        trace = trace * 10 + 3;
        return 0;
    }
    static int later() {
        trace = trace * 10 + 4;
        return 5;
    }
    static int combine(int first, int second, int third) {
        return first * 100 + second * 10 + third;
    }
    static int run() {
        long value = 4294967296L;
        int narrowed = (int) value++;
        if (narrowed != 0 || value != 4294967297L) return 1;
        double widened = (double) value++;
        if (widened != 4294967297.0 || value != 4294967298L) return 2;
        int before = (int) ++value;
        if (before != 3 || value != 4294967299L) return 3;

        long wrapping = 9223372036854775807L;
        int oldLowBits = (int) wrapping++;
        if (oldLowBits != -1 || wrapping != -9223372036854775807L - 1) return 4;
        int small = 256;
        byte oldByte = (byte) small++;
        if (oldByte != 0 || small != 257) return 5;

        int[] values = {7, 10};
        int slot = 2;
        int old = values[--slot]++;
        if (old != 10 || values[1] != 11 || slot != 1) return 6;
        int next = values[slot--]++;
        if (next != 11 || values[1] != 12 || slot != 0) return 7;
        int nested = combine(values[slot++]++, values[--slot]++, slot);
        if (nested != 780 || values[0] != 9 || slot != 0) return 8;

        chosen = new Holder(41);
        trace = 0;
        receiverCalls = 0;
        int fieldOrder = combine((int) receiver().value++, (int) ++receiver().value, later());
        if (fieldOrder != 4535 || chosen.value != 43 || receiverCalls != 2 || trace != 114) return 9;

        numbers = new long[] {7};
        trace = 0;
        arrayCalls = 0;
        indexCalls = 0;
        int arrayOrder = combine((int) array()[index()]++, (int) --array()[index()], later());
        if (arrayOrder != 775 || numbers[0] != 7 || arrayCalls != 2 || indexCalls != 2 || trace != 23234) return 10;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
