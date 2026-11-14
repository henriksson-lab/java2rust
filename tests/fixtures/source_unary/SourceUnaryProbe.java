package p;

public class SourceUnaryProbe {
    static class Cell {
        byte b = -128;
        short s = -32768;
        char c = 65535;
        int i = 5;
        long l = 8;
        float f = 1.5f;
        double d = 2.5;
        boolean flag = false;
    }
    static byte staticByte = -128;
    static int staticBytePositive = +staticByte;
    static int staticByteNegative = -staticByte;
    static char staticChar = 65535;
    static int staticCharPositive = +staticChar;
    static int staticCharNegative = -staticChar;
    static final Cell CELL = new Cell();
    static int calls;
    static Cell owner() { calls++; return CELL; }
    static int pick(byte value) { return 2; }
    static int pick(short value) { return 3; }
    static int pick(char value) { return 4; }
    static int pick(int value) { return 1; }
    static int pick(long value) { return 5; }
    static int pick(float value) { return 6; }
    static int pick(double value) { return 7; }
    static int pick(boolean value) { return 8; }
    static double consume(double value) { return value; }
    public static int run() {
        if (staticBytePositive != -128 || staticByteNegative != 128 || staticCharPositive != 65535 || staticCharNegative != -65535) { return 1; }
        calls = 0;
        if (pick(-owner().d) != 7 || calls != 1) { return 2; }
        if (consume(-owner().d) != -2.5 || calls != 2) { return 3; }
        if (pick(-owner().b) != 1 || calls != 3) { return 4; }
        if (pick(+owner().s) != 1 || calls != 4) { return 5; }
        if (pick(~owner().c) != 1 || calls != 5) { return 6; }
        if (pick(-owner().l) != 5 || calls != 6) { return 7; }
        if (pick(+owner().f) != 6 || calls != 7) { return 8; }
        if (pick(!owner().flag) != 8 || calls != 8) { return 9; }
        if (pick(owner().b++) != 2 || calls != 9 || CELL.b != -127) { return 10; }
        if (pick(++owner().s) != 3 || calls != 10 || CELL.s != -32767) { return 11; }
        if (pick(owner().c--) != 4 || calls != 11 || CELL.c != 65534) { return 12; }
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) { throw new AssertionError(result); }
        System.out.println(result);
    }
}
