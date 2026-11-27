public class ConstructorBase {
    public int initialized = ConstructorTrace.step(8,80);
    public final int value;
    public final Object base;
    public ConstructorBase(int value,Object input) {
        this.value = value;
        this.base = input;
        ConstructorTrace.escaped = this;
        ConstructorTrace.step(5,0);
    }
}
