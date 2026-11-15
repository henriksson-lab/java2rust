package phantomview;
interface Frame<T,A,R> { R read(); }
interface Producer<A> { A get(); }
interface Finish<A,R> { R map(A value); }
class State { int value; }
class Item {
    int value;
    Item(int value) { this.value=value; }
    String text() { return "v"+value; }
}
class Cell<A> implements Frame<Object,A,String> {
    final Producer<A> factory;
    final Finish<A,String> finish;
    int bias;
    Cell(Producer<A> factory, Finish<A,String> finish) { this.factory=factory; this.finish=finish; }
    public String read() { return finish.map(factory.get())+":"+bias; }
}
public class PhantomInterfaceViewAudit {
    static Frame<Object,?,String> view(Cell<Item> cell) { return cell; }
    static Frame<Object,?,String> fresh(State state) {
        return new Cell<>(()->new Item(state.value), item->item.text());
    }
    public static int run() {
        State state=new State();state.value=3;
        Cell<Item> typed=new Cell<>(()->new Item(state.value), item->item.text());
        Frame<Object,?,String> first=view(typed);
        Frame<Object,?,String> second=view(typed);
        if (first!=typed || first!=second) return 1;
        typed.bias=2;
        if (!"v3:2".equals(first.read())) return 2;
        state.value=4;
        if (!"v4:2".equals(second.read())) return 3;
        Frame<Object,?,String> born=fresh(state);
        state.value=5;
        if (!"v5:0".equals(born.read())) return 4;
        if (born==first) return 5;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
