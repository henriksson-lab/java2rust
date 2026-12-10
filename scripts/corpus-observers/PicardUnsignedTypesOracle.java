import picard.util.UnsignedTypeUtil;

public final class PicardUnsignedTypesOracle {
    public static void main(String[] args) {
        for (int bits = 0; bits <= 0xff; bits++) {
            byte value = (byte) bits;
            System.out.printf("byte=%d,%d,%d%n", bits,
                    UnsignedTypeUtil.uByteToInt(value), UnsignedTypeUtil.uByteToShort(value));
        }
        for (int bits = 0; bits <= 0xffff; bits++) {
            System.out.printf("short=%d,%d%n", bits, UnsignedTypeUtil.uShortToInt((short) bits));
        }
        for (int value : new int[] {0, 1, 0x7fff, 0x8000, 0xffff, 0x10000, 0x12345678,
                0x007fffff, 0x00800000, 0x3f800000, 0x7f800000, 0xff800000, 0x7fc12345,
                Integer.MAX_VALUE, Integer.MIN_VALUE, 0x89abcdef, -2, -1}) {
            System.out.printf("int=%d,%d,%08x%n", value, UnsignedTypeUtil.uIntToLong(value),
                    Float.floatToRawIntBits(UnsignedTypeUtil.uIntToFloat(value)));
        }
    }
}
