import org.locationtech.jts.geom.Dimension;
import org.locationtech.jts.geom.Location;
import org.locationtech.jts.geom.Position;

public final class JtsGeometryDimensionLocationOracle {
    public static void main(String[] args) {
        for (int value : new int[] {Dimension.DONTCARE, Dimension.TRUE, Dimension.FALSE,
                Dimension.P, Dimension.L, Dimension.A}) {
            char symbol = Dimension.toDimensionSymbol(value);
            System.out.println("dimension=" + value + "|" + symbol + "|" + Dimension.toDimensionValue(symbol));
        }
        for (char symbol : new char[] {'f', 't', 'F', 'T', '*', '0', '1', '2'}) {
            System.out.println("parse=" + symbol + "|" + Dimension.toDimensionValue(symbol));
        }
        for (int value : new int[] {Location.NONE, Location.INTERIOR, Location.BOUNDARY, Location.EXTERIOR}) {
            System.out.println("location=" + value + "|" + Location.toLocationSymbol(value));
        }
        for (int value : new int[] {Position.ON, Position.LEFT, Position.RIGHT, -8, 41}) {
            System.out.println("opposite=" + value + "|" + Position.opposite(value));
        }
        failure("bad-dimension-value", () -> Dimension.toDimensionSymbol(-4));
        failure("bad-dimension-symbol", () -> Dimension.toDimensionValue('x'));
        failure("non-ascii-symbol", () -> Dimension.toDimensionValue('\u0131'));
        failure("bad-location-value", () -> Location.toLocationSymbol(3));
    }

    private static void failure(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + "=returned");
        } catch (IllegalArgumentException ex) {
            System.out.println(label + "=" + ex.getClass().getName() + "|" + ex.getMessage());
        }
    }
}
