import java.util.Objects;
import java.util.Spliterator;
import java.util.function.Consumer;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;

public class InheritedManagedFactoryProbe {
    static int births;
    static boolean failBirth;
    static int shadowCalls;
    static final class Sink {
        void accept(Item value) { throw new AssertionError("uninvoked null bound sink"); }
    }
    interface Item { int value(); }
    static final class Value implements Item {
        final int value;
        Value(int value) { this.value=value; }
        public int value() { return value; }
    }
    interface Api extends Item {
        default Stream<Item> make(long n, Api source) {
            Objects.requireNonNull(source, "source");
            return StreamSupport.stream(new Cursor(0,n,source,this),false);
        }
    }
    static final class Child implements Api {
        int state;
        Child(int state) { this.state=state; }
        public int value() { return state++; }
        // These belong to the physical receiver, not Api's declaring scope.
        static final class Objects {
            static Api requireNonNull(Api value, String message) {
                shadowCalls++; throw new AssertionError("physical Objects shadow");
            }
        }
        static final class StreamSupport {
            static Stream<Item> stream(Spliterator<Item> source, boolean parallel) {
                shadowCalls++; throw new AssertionError("physical StreamSupport shadow");
            }
        }
        static final class Cursor {
            Cursor(long start,long end,Api source,Api rng) {
                shadowCalls++; throw new AssertionError("physical Cursor shadow");
            }
        }
    }
    static final class Cursor implements Spliterator<Item> {
        long position;
        final long end;
        final Api source;
        final Api rng;
        Cursor(long start,long end,Api source,Api rng) {
            position=start; this.end=end; this.source=source; this.rng=rng;
        }
        public boolean tryAdvance(Consumer<? super Item> action) {
            Objects.requireNonNull(action,"action");
            long p=position;
            if(p>=end)return false;
            position=p+1;
            action.accept(new Value(source.value()+rng.value()));
            return true;
        }
        public void forEachRemaining(Consumer<? super Item> action) {
            Objects.requireNonNull(action,"action");
            long p=position;
            if(p<end) {
                position=end;
                do {action.accept(new Value(source.value()+rng.value()));}while(++p<end);
            }
        }
        public Spliterator<Item> trySplit() {
            long start=position;
            long middle=(start+end)>>>1;
            if(middle<=start)return null;
            position=middle;
            return new Cursor(start,middle,source,rng);
        }
        public long estimateSize() { return end-position; }
        public int characteristics() {
            births++;
            if(failBirth)throw new IllegalArgumentException("characteristics birth");
            return SIZED|SUBSIZED|NONNULL|IMMUTABLE;
        }
    }
    public static int run() {
        births=0; failBirth=false; shadowCalls=0;
        Child child=new Child(10);
        Stream<Item> stream=child.make(3,child);
        if(child.state!=10)throw new AssertionError("factory must remain lazy");
        long sum=stream.mapToLong(Item::value).sum();
        if(sum!=75||child.state!=16)throw new AssertionError("same source/this headers and inherited factory");
        boolean failed=false;
        try { child.make(0,null); } catch(NullPointerException expected) { failed=true; }
        if(!failed)throw new AssertionError("original default prefix/null check");
        if(shadowCalls!=0)return 1;
        int afterCore=child.state;
        Stream<Item> first=child.make(1,child);
        Stream<Item> second=child.make(1,child);
        Stream<Item> alias=first;
        if(first==second || alias!=first || child.state!=afterCore)return 2;
        if(first.mapToLong(Item::value).sum()!=33 || child.state!=18)return 3;
        if(second.mapToLong(Item::value).sum()!=37 || child.state!=20)return 4;
        try { alias.count(); return 5; } catch(IllegalStateException expected) { }
        int beforeBirth=child.state;
        int beforeNullBirths=births;
        try { child.make(0,null); return 6; } catch(NullPointerException expected) { }
        if(births!=beforeNullBirths || child.state!=beforeBirth)return 7;
        failBirth=true;
        try { child.make(0,child); return 8; } catch(IllegalArgumentException expected) { }
        failBirth=false;
        if(births!=beforeNullBirths+1 || child.state!=beforeBirth)return 9;
        // Bound method-reference failure happens before the terminal starts;
        // this same stream remains reusable and no source draws have occurred.
        Stream<Item> pending=child.make(1,child);
        Sink absent=null;
        try { pending.forEach(absent::accept); return 10; } catch(NullPointerException expected) { }
        if(child.state!=beforeBirth)return 11;
        if(pending.mapToLong(Item::value).sum()!=41 || child.state!=22)return 12;
        // The source method publishes bulk exhaustion before its first Action.
        Cursor cursor=new Cursor(0,3,child,child);
        Cursor cursorAlias=cursor;
        final int[] callbacks={0};
        int beforeBulk=child.state;
        try { cursor.forEachRemaining(value->{callbacks[0]++;throw new IllegalArgumentException("sink");});return 13; }
        catch(IllegalArgumentException expected) { }
        if(callbacks[0]!=1 || child.state!=beforeBulk+2 || cursorAlias.position!=3)return 14;
        if(cursorAlias.tryAdvance(value->{callbacks[0]++;}) || callbacks[0]!=1)return 15;
        // Nullable Actions are rejected even by an exhausted provider.
        try { cursorAlias.tryAdvance(null); return 16; } catch(NullPointerException expected) { }
        try { cursorAlias.forEachRemaining(null); return 17; } catch(NullPointerException expected) { }
        if(cursorAlias.position!=3 || child.state!=beforeBulk+2)return 18;
        Child other=new Child(100);
        int childBefore=child.state;
        Stream<Item> splitHeaders=child.make(1,other);
        if(child.state!=childBefore || other.state!=100)return 19;
        if(splitHeaders.mapToLong(Item::value).sum()!=childBefore+100L || child.state!=childBefore+1 || other.state!=101)return 20;
        Stream<Item> closed=child.make(1,child);
        int beforeClosed=child.state;
        closed.close();
        try { closed.count(); return 21; } catch(IllegalStateException expected) { }
        if(child.state!=beforeClosed || shadowCalls!=0)return 22;
        return 0;
    }
    public static void main(String[] args) {
        int actual=run();
        if(actual!=0)throw new AssertionError("inherited factory case "+actual);
        System.out.println("inherited-managed-factory-ok");
    }
}
