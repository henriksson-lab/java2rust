package constructorentry;
interface Make { Value create(int n) throws Problem; }
interface Sink { void create(int n) throws Problem; }
class Problem extends Exception { Problem() { super("constructor"); } }
class Value {
    static int births;
    final int value;
    Value(int n) throws Problem {
        births++;
        if (n<0) throw new Problem();
        value=n;
    }
}
enum Choice {
    VALUE(Value::new);
    final Make factory;
    Choice(Make factory) { this.factory=factory; }
}
public class SourceConstructorEntryAudit {
    public static int run() throws Problem {
        Value.births=0;
        Make maker=Choice.VALUE.factory;
        if (Value.births!=0) return 1;
        Value first=maker.create(7);
        Value second=maker.create(9);
        if (first==second || first.value!=7 || second.value!=9 || Value.births!=2) return 2;
        try { maker.create(-1); return 3; }
        catch (Problem expected) { if (!"constructor".equals(expected.getMessage())) return 4; }
        if (Value.births!=3) return 5;
        Sink sink=Value::new;
        if (Value.births!=3) return 6;
        sink.create(11);
        if (Value.births!=4) return 7;
        try { sink.create(-2); return 8; }
        catch (Problem expected) { if (!"constructor".equals(expected.getMessage())) return 9; }
        if (Value.births!=5) return 10;
        Value last=maker.create(13);
        if (last==first || last.value!=13 || Value.births!=6) return 11;
        return 0;
    }
    public static void main(String[] args) throws Problem { System.out.println(run()); }
}
