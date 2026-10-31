public class ExactArithmeticProbe {
    private static int effects;
    private static int mark(int digit, int value) { effects = effects * 10 + digit; return value; }
    public static int run() {
        if (Math.addExact(17, -9) != 8 || Math.subtractExact(-17, -9) != -8) return 1;
        if (Math.addExact(2147483647L, 1) != 2147483648L) return 2;
        if (Math.subtractExact(-2147483648L, 1) != -2147483649L) return 3;
        if (Math.addExact(Long.MAX_VALUE, -1L) != Long.MAX_VALUE - 1L) return 4;
        if (Math.subtractExact(Long.MIN_VALUE, -1L) != Long.MIN_VALUE + 1L) return 5;
        try { Math.addExact(Integer.MAX_VALUE, 1); return 6; }
        catch (ArithmeticException ex) { if (!"integer overflow".equals(ex.getMessage())) return 7; }
        try { Math.subtractExact(Integer.MIN_VALUE, 1); return 8; }
        catch (ArithmeticException ex) { if (!"integer overflow".equals(ex.getMessage())) return 9; }
        try { Math.subtractExact(Integer.MAX_VALUE, -1); return 10; }
        catch (ArithmeticException ex) { if (!"integer overflow".equals(ex.getMessage())) return 11; }
        try { Math.addExact(Long.MAX_VALUE, 1L); return 12; }
        catch (ArithmeticException ex) { if (!"long overflow".equals(ex.getMessage())) return 13; }
        try { Math.subtractExact(Long.MIN_VALUE, 1L); return 14; }
        catch (ArithmeticException ex) { if (!"long overflow".equals(ex.getMessage())) return 15; }
        try { Math.subtractExact(Long.MAX_VALUE, -1L); return 16; }
        catch (ArithmeticException ex) { if (!"long overflow".equals(ex.getMessage())) return 17; }
        effects = 0;
        try { Math.addExact(mark(1, Integer.MAX_VALUE), mark(2, 1)); return 18; }
        catch (ArithmeticException expected) { }
        if (effects != 12) return 19;
        effects = 0;
        if (Math.subtractExact(mark(3, 10), mark(4, 7)) != 3 || effects != 34) return 20;
        if (Math.multiplyExact(11, -7) != -77 || Math.multiplyExact(2147483647L, 2) != 4294967294L) return 21;
        try { Math.multiplyExact(Long.MAX_VALUE, 2L); return 22; }
        catch (ArithmeticException expected) { }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
