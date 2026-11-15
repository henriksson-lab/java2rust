package ownerinference;
interface Sup<A> { A get(); }
interface Fn<A,R> { R apply(A value); }
interface Like<T,A,R> { R get(); }
class State { int value; }
class Joiner {
    static int births;
    static Joiner last;
    int value;
    Joiner(int value) { births++; this.value=value; last=this; }
    String text() { return "v"+value; }
}
class Cell<A> implements Like<Object,A,String> {
    final Sup<A> factory;
    final Fn<A,String> finish;
    Cell(Sup<A> factory, Fn<A,String> finish) { this.factory=factory; this.finish=finish; }
    public String get() { return finish.apply(factory.get()); }
}
public class ConstructorOwnerInferenceAudit {
    static Cell<?> make(State state) {
        return new Cell<>(()->new Joiner(state.value), a->a.text());
    }
    static Like<Object,?,String> collector(State state) {
        return new Cell<>(()->new Joiner(state.value), a->a.text());
    }
    public static int run() {
        Joiner.births=0;
        Joiner.last=null;
        State state=new State();
        state.value=7;
        Cell<?> cell=make(state);
        Like<Object,?,String> projected=collector(state);
        if (Joiner.births!=0 || Joiner.last!=null) return 1;
        if (!"v7".equals(cell.get()) || Joiner.births!=1) return 2;
        Joiner first=Joiner.last;
        first.value=70;
        state.value=9;
        if (!"v9".equals(cell.get()) || Joiner.births!=2) return 3;
        Joiner second=Joiner.last;
        if (first==second || first.value!=70 || second.value!=9) return 4;
        state.value=11;
        if (!"v11".equals(projected.get()) || Joiner.births!=3) return 5;
        if (Joiner.last==first || Joiner.last==second || second.value!=9) return 6;
        State alias=state;
        alias.value=13;
        if (!"v13".equals(cell.get()) || Joiner.births!=4) return 7;
        if (first.value!=70 || second.value!=9) return 8;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
