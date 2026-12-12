public final class JahmmMathRandomCaller {
    public static boolean shortNameInRange() {
        double sample = Math.random();
        return sample >= 0.0 && sample < 1.0;
    }

    public static boolean qualifiedInRange() {
        double sample = java.lang.Math.random();
        return sample >= 0.0 && sample < 1.0;
    }
}
