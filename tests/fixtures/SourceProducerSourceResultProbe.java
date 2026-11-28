interface SourceResultProducer<T,E extends Throwable> {
    T apply(String text) throws E;
}
class SourceResultToken { int value; SourceResultToken(int value) { this.value=value; } }
class SourceResultFailure extends Exception { SourceResultFailure() { super("selected"); } }
class SourceResultState implements SourceResultProducer<SourceResultToken,SourceResultFailure> {
    final SourceResultToken token; int calls; boolean absent; SourceResultFailure failure;
    SourceResultState(SourceResultToken token) { this.token=token; }
    public SourceResultToken apply(String text) throws SourceResultFailure {
        calls++;
        if (failure!=null) throw failure;
        if (absent) return null;
        token.value++;
        return token;
    }
}
public class SourceProducerSourceResultProbe {
    static SourceResultProducer<?,?> saved;
    static SourceResultProducer<SourceResultToken,SourceResultFailure> ordinary(SourceResultState state) { return state; }
    static SourceResultToken unrelated(SourceResultToken token) { return token; }
    @SuppressWarnings({"rawtypes","unchecked"})
    static SourceResultProducer<String,SourceResultFailure> raw(SourceResultState state) { return (SourceResultProducer)state; }
    static void retain(SourceResultProducer<?,?> value) { saved=value; }
    public static int run() throws Throwable {
        SourceResultToken token=new SourceResultToken(1);
        SourceResultState state=new SourceResultState(token);
        SourceResultProducer<SourceResultToken,SourceResultFailure> first=ordinary(state);
        retain(state);
        if (state.calls!=0 || first!=state || saved!=state) return 1;
        if (first.apply("one")!=token || saved.apply("two")!=token || state.calls!=2 || token.value!=3) return 2;
        SourceResultProducer<String,SourceResultFailure> wrong=raw(state);
        wrong.apply("discarded");
        if (state.calls!=3 || token.value!=4) return 3;
        try { String text=wrong.apply("checked"); return 4; }
        catch (ClassCastException expected) { }
        state.absent=true;
        if (first.apply("null")!=null || state.calls!=5) return 5;
        state.absent=false;
        SourceResultFailure failure=new SourceResultFailure();state.failure=failure;
        try { first.apply("failure"); return 6; }
        catch (SourceResultFailure actual) { if (actual!=failure) return 7; }
        return state.calls==6 ? 0 : 8;
    }
    public static void main(String[] args) throws Throwable { int result=run();if(result!=0)throw new AssertionError(result);System.out.println(0); }
}
