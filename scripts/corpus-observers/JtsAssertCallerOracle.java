public final class JtsAssertCallerOracle {
    public static void main(String[] args) {
        for (int scenario = 0; scenario < 5; ++scenario) {
            System.out.println(JtsAssertCaller.exercise(scenario));
        }
    }
}
