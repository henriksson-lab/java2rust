import java.util.function.Consumer;
public class SourceProtocolItemProjectionCaller {
    static final class Counter implements SourceProtocolItemProjectionProbe.Item {
        int value;
        Counter(int value) { this.value=value; }
        public int add(int delta) { value+=delta; return value; }
    }
    public static void main(String[] args) {
        Counter counter=new Counter(7);
        SourceProtocolItemProjectionProbe.Cursor cursor=new SourceProtocolItemProjectionProbe.Cursor(0,3,counter,false);
        Object[] captured=new Object[1];
        Consumer<Object> action=value->{
            if (value!=counter) throw new AssertionError("identity");
            captured[0]=value;
            if (((SourceProtocolItemProjectionProbe.Item)value).add(2)!=counter.value) throw new AssertionError("state");
        };
        if (!cursor.tryAdvance(action) || counter.value!=9 || captured[0]!=counter) throw new AssertionError("advance");
        cursor.forEachRemaining(action);
        if (counter.value!=13 || cursor.estimateSize()!=0 || captured[0]!=counter) throw new AssertionError("bulk");
        try { cursor.tryAdvance(null); throw new AssertionError("null action"); } catch (NullPointerException expected) {}
        SourceProtocolItemProjectionProbe.Cursor failed=new SourceProtocolItemProjectionProbe.Cursor(0,3,counter,true);
        try {failed.tryAdvance(action); throw new AssertionError("producer throw");} catch (IllegalStateException expected) {}
        if (failed.estimateSize()!=2 || counter.value!=13) throw new AssertionError("advance commit");
        try {failed.forEachRemaining(action); throw new AssertionError("bulk throw");} catch (IllegalStateException expected) {}
        if (failed.estimateSize()!=0 || counter.value!=13) throw new AssertionError("bulk commit");
        SourceProtocolItemProjectionProbe.Cursor thrown=new SourceProtocolItemProjectionProbe.Cursor(0,2,counter,false);
        try {thrown.tryAdvance(value->{throw new IllegalArgumentException("action");}); throw new AssertionError("action throw");} catch (IllegalArgumentException expected) {}
        if (thrown.estimateSize()!=1 || counter.value!=13) throw new AssertionError("action commit");
        System.out.println("source-protocol-item=ok");
    }
}
