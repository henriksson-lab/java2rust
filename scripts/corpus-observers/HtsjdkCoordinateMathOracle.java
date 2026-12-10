import htsjdk.samtools.util.CoordMath;

public final class HtsjdkCoordinateMathOracle {
    public static void main(String[] args) {
        int[][] cases = {
            {1, 1, 1, 1}, {1, 100, 100, 170}, {1, 100, 101, 170},
            {20, 40, 25, 30}, {25, 30, 20, 40}, {20, 19, 20, 25},
            {20, 15, 16, 18}, {10, 20, 19, 18}, {Integer.MIN_VALUE, Integer.MAX_VALUE, -1, 0},
            {Integer.MAX_VALUE, Integer.MAX_VALUE, Integer.MIN_VALUE, Integer.MIN_VALUE}
        };
        for (int[] row : cases) {
            int start = row[0];
            int end = row[1];
            int start2 = row[2];
            int end2 = row[3];
            int length = CoordMath.getLength(start, end);
            System.out.printf("range=%d,%d,%d,%d|%d,%d,%d|%b,%b,%d%n",
                    start, end, start2, end2, length, CoordMath.getStart(end, length),
                    CoordMath.getEnd(start, length), CoordMath.overlaps(start, end, start2, end2),
                    CoordMath.encloses(start, end, start2, end2), CoordMath.getOverlap(start, end, start2, end2));
        }
        for (int[] row : new int[][] {{100, 0}, {100, 99}, {0, 0}, {7, -1}, {10, Integer.MAX_VALUE}}) {
            System.out.printf("cycle=%d,%d|%d,%d%n", row[0], row[1],
                    CoordMath.getCycle(false, row[0], row[1]), CoordMath.getCycle(true, row[0], row[1]));
        }
    }
}
