import htsjdk.samtools.util.BlockCompressedFilePointerUtil;
import java.util.Locale;

public final class HtsjdkVirtualFilePointerOracle {
    private static void validation(String label, long address, int offset) {
        try {
            System.out.println(label + "=" + BlockCompressedFilePointerUtil.makeFilePointer(address, offset));
        } catch (IllegalArgumentException ex) {
            System.out.println(label + "=" + ex.getClass().getName() + "|" + ex.getMessage());
        }
    }

    public static void main(String[] args) {
        Locale.setDefault(Locale.Category.FORMAT, Locale.US);
        long max = BlockCompressedFilePointerUtil.makeFilePointer(
                BlockCompressedFilePointerUtil.MAX_BLOCK_ADDRESS, BlockCompressedFilePointerUtil.MAX_OFFSET);
        long signChange = BlockCompressedFilePointerUtil.makeFilePointer(1L << 47);
        long early = BlockCompressedFilePointerUtil.makeFilePointer(7, 42);
        long adjacent = BlockCompressedFilePointerUtil.makeFilePointer(8);
        System.out.println("max=" + max + "|" + BlockCompressedFilePointerUtil.asString(max));
        System.out.println("signChange=" + BlockCompressedFilePointerUtil.asString(signChange));
        System.out.println("early=" + early + "|" + BlockCompressedFilePointerUtil.asString(early));
        System.out.println("addressOffset=" + BlockCompressedFilePointerUtil.asAddressOffsetString(max));
        System.out.println("fields=" + BlockCompressedFilePointerUtil.getBlockAddress(signChange) + "|"
                + BlockCompressedFilePointerUtil.getBlockOffset(max));
        System.out.println("compare=" + BlockCompressedFilePointerUtil.compare(0, signChange) + "|"
                + BlockCompressedFilePointerUtil.compare(signChange, 0) + "|"
                + BlockCompressedFilePointerUtil.compare(signChange, max) + "|"
                + BlockCompressedFilePointerUtil.compare(max, max));
        System.out.println("adjacent=" + BlockCompressedFilePointerUtil.areInSameOrAdjacentBlocks(early, early)
                + "|" + BlockCompressedFilePointerUtil.areInSameOrAdjacentBlocks(early, adjacent)
                + "|" + BlockCompressedFilePointerUtil.areInSameOrAdjacentBlocks(adjacent, early)
                + "|" + BlockCompressedFilePointerUtil.areInSameOrAdjacentBlocks(max, 0));
        System.out.println("shift=" + BlockCompressedFilePointerUtil.shift(early, -7)
                + "|" + BlockCompressedFilePointerUtil.shift(early, 1)
                + "|" + BlockCompressedFilePointerUtil.shift(max, Long.MAX_VALUE));
        try {
            BlockCompressedFilePointerUtil.shift(early, Long.MAX_VALUE);
            throw new AssertionError("an overflowing shift must fail");
        } catch (IllegalArgumentException ex) {
            System.out.println("shiftOverflow=" + ex.getMessage());
        }
        validation("negativeOffset", -1, -1);
        validation("negativeAddress", -1, 0x10000);
        validation("largeOffset", 1L << 48, 0x10000);
        validation("largeAddress", 1L << 48, 0);
        Locale.setDefault(Locale.Category.FORMAT, Locale.forLanguageTag("ar-EG"));
        System.out.println("localizedDefault=" + BlockCompressedFilePointerUtil.asString(early));
        System.out.println("explicitUS=" + BlockCompressedFilePointerUtil.asAddressOffsetString(early));
    }
}
