package inheritedapi;
import java.util.function.DoubleSupplier;
public abstract class Root {
    protected abstract double next(double x);
    public DoubleSupplier make(final double x) {
        return new DoubleSupplier() {
            public double getAsDouble() { return next(x); }
        };
    }
    public double evaluate(double x) { return make(x).getAsDouble(); }
    public int plain(int value) { return value + 1; }
}
