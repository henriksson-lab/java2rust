public final class RawComparableFormalProbe {
    private static Object argument() {
        throw new IllegalStateException("argument evaluated");
    }

    private static int compare(Comparable receiver) {
        return receiver.compareTo(argument());
    }

    public static int run() {
        try {
            compare(null);
            return 1;
        } catch (IllegalStateException expected) {
            return 0;
        } catch (NullPointerException tooEarly) {
            return 2;
        }
    }

    public static void main(String[] args) {
        System.out.println(run());
    }
}
