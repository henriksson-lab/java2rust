public class CharNarrowingProbe {
    static final byte[] TABLE = {'0', '9', '+', '/', '='};
    static final byte SINGLE = '0';
    static final String SINGLE_TEXT = "" + SINGLE;
    static int calls;
    static char next() { calls++; return '\uffff'; }
    static byte[][] rows() { return new byte[][] {{'a'}, {'b', 'c'}}; }
    static byte[] first(byte[][] rows) { return rows[0]; }
    static byte zero() { return '0'; }
    public static int run() {
        byte[] local = {'A', '\u0000', '\u007f', (byte) '\u0080', (byte) '\uffff'};
        short[] words = {'\u0000', '\u7fff', (short) '\u8000', (short) '\uffff'};
        char[] units = {0, 127, 0x8000, 0xffff};
        if (TABLE[0] != 48 || TABLE[4] != 61 || local[0] != 65 || local[2] != 127 || local[3] != -128 || local[4] != -1) return 1;
        if (words[1] != 32767 || words[2] != -32768 || words[3] != -1 || units[2] != '\u8000') return 2;
        calls = 0;
        byte value = (byte) next();
        if (value != -1 || calls != 1) return 3;
        char unit = '\uffff';
        if ((int) unit != 65535 || (long) unit != 65535L || (short) unit != -1) return 4;
        byte[][] nested = {{'x', 'y'}, {'z'}};
        if (nested[0][1] != 121 || nested[1][0] != 122) return 5;
        byte[][] escaped = rows();
        byte[] retained = first(escaped);
        retained[0] = 'z';
        if (escaped[0][0] != 122 || escaped[1].length != 2) return 6;
        escaped[0] = new byte[] {'p', 'q'};
        if (retained[0] != 122 || escaped[0][0] != 112 || escaped[0].length != 2) return 7;
        byte direct = 'A';
        if (direct != 65 || zero() != 48 || SINGLE != 48 || !SINGLE_TEXT.equals("48")) return 8;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
