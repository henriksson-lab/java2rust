import java.util.*;
import java.util.function.*;
import java.util.stream.*;

/** Independent JVM observations, not translator-generated code. */
public class SpliteratorConstructionOracle {
    static final List<String> events = new ArrayList<>();
    static int checks;
    static void check(boolean condition) { ++checks; if (!condition) throw new AssertionError(events); }
    static class Failure extends RuntimeException {}
    static class State {
        final int flags, failure;
        State(int flags, int failure) { this.flags = flags; this.failure = failure; }
        int flags() { events.add("characteristics"); if (failure == 1) throw new Failure(); return flags; }
        long size() { events.add("estimateSize"); return 0; }
        <T> Comparator<T> comparator() {
            events.add("getComparator"); if (failure == 2) throw new Failure();
            return failure == 3 ? (a,b) -> 0 : null;
        }
    }
    static class O implements Spliterator<Integer> {
        final State s; O(State s) { this.s=s; }
        public boolean tryAdvance(Consumer<? super Integer> a) { events.add("advance"); return false; }
        public void forEachRemaining(Consumer<? super Integer> a) { events.add("bulk"); }
        public Spliterator<Integer> trySplit() { events.add("split"); return null; }
        public long estimateSize() { return s.size(); }
        public int characteristics() { return s.flags(); }
        public Comparator<? super Integer> getComparator() { return s.comparator(); }
    }
    static class I implements Spliterator.OfInt {
        final State s; I(State s) { this.s=s; }
        public boolean tryAdvance(IntConsumer a) { events.add("advance"); return false; }
        public void forEachRemaining(IntConsumer a) { events.add("bulk"); }
        public Spliterator.OfInt trySplit() { events.add("split"); return null; }
        public long estimateSize() { return s.size(); }
        public int characteristics() { return s.flags(); }
        public Comparator<? super Integer> getComparator() { return s.comparator(); }
    }
    static class L implements Spliterator.OfLong {
        final State s; L(State s) { this.s=s; }
        public boolean tryAdvance(LongConsumer a) { events.add("advance"); return false; }
        public void forEachRemaining(LongConsumer a) { events.add("bulk"); }
        public Spliterator.OfLong trySplit() { events.add("split"); return null; }
        public long estimateSize() { return s.size(); }
        public int characteristics() { return s.flags(); }
        public Comparator<? super Long> getComparator() { return s.comparator(); }
    }
    static class D implements Spliterator.OfDouble {
        final State s; D(State s) { this.s=s; }
        public boolean tryAdvance(DoubleConsumer a) { events.add("advance"); return false; }
        public void forEachRemaining(DoubleConsumer a) { events.add("bulk"); }
        public Spliterator.OfDouble trySplit() { events.add("split"); return null; }
        public long estimateSize() { return s.size(); }
        public int characteristics() { return s.flags(); }
        public Comparator<? super Double> getComparator() { return s.comparator(); }
    }
    @SuppressWarnings("unchecked")
    static BaseStream<?,?> stream(int kind, State s, boolean supplied) {
        switch(kind) {
        case 0: return supplied ? StreamSupport.stream(() -> { events.add("supply"); return new O(s); },s.flags,false) : StreamSupport.stream(new O(s),false);
        case 1: return supplied ? StreamSupport.intStream(() -> { events.add("supply"); return new I(s); },s.flags,false) : StreamSupport.intStream(new I(s),false);
        case 2: return supplied ? StreamSupport.longStream(() -> { events.add("supply"); return new L(s); },s.flags,false) : StreamSupport.longStream(new L(s),false);
        default: return supplied ? StreamSupport.doubleStream(() -> { events.add("supply"); return new D(s); },s.flags,false) : StreamSupport.doubleStream(new D(s),false);
        }
    }
    static void terminal(BaseStream<?,?> stream, int kind, boolean count) {
        switch(kind) {
        case 0: if(count)check(((Stream<?>)stream).count()==0); else ((Stream<?>)stream).forEach(x -> events.add("action")); break;
        case 1: if(count)check(((IntStream)stream).count()==0); else ((IntStream)stream).forEach((int x) -> events.add("action")); break;
        case 2: if(count)check(((LongStream)stream).count()==0); else ((LongStream)stream).forEach((long x) -> events.add("action")); break;
        default: if(count)check(((DoubleStream)stream).count()==0); else ((DoubleStream)stream).forEach((double x) -> events.add("action"));
        }
    }
    public static void main(String[] args) {
        for(int kind=0; kind<4; ++kind) for(boolean supplied:new boolean[]{false,true})
        for(int flags:new int[]{0,Spliterator.SIZED,Spliterator.SORTED,Spliterator.SORTED|Spliterator.SIZED})
        for(int failure=0; failure<4; ++failure) for(boolean count:new boolean[]{false,true}) {
            events.clear(); String phase="construct"; BaseStream<?,?> stream=null; boolean failed=false;
            try {
                stream=stream(kind,new State(flags,failure),supplied); events.add("constructed");
                check(!events.contains("supply") && !events.contains("estimateSize") && !events.contains("bulk"));
                phase="terminal"; events.add("terminal"); terminal(stream,kind,count); events.add("done");
            } catch(Failure expected) { failed=true; events.add("failure@"+phase); }
            // Direct metadata failures precede a returned stream; supplier APIs defer source acquisition.
            if(!supplied && (failure==1 || failure==2 && (flags&Spliterator.SORTED)!=0)) {
                check(failed && stream==null && !events.contains("terminal"));
            }
            check(!events.contains("advance") && !events.contains("split") && !events.contains("action"));
            System.out.println(kind+":"+supplied+":"+flags+":"+failure+":"+count+"\t"+String.join(",",events));
        }
        System.out.println("checks\t"+checks);
    }
}
