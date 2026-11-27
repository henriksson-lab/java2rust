public class ConstructorProbe extends ConstructorBase {
    public int derived = ConstructorTrace.step(9,90);
    public final Object own;
    public ConstructorProbe(Object input) {
        this(ConstructorTrace.step(1,7),ConstructorTrace.ref(2,input));
        ConstructorTrace.step(7,0);
    }
    public ConstructorProbe(int value,Object input) {
        super(ConstructorTrace.step(3,value),ConstructorTrace.ref(4,input));
        this.own = input;
        ConstructorTrace.step(6,0);
    }
}
