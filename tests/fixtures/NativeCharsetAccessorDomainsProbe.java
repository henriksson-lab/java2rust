import java.nio.charset.Charset;
import java.nio.charset.CharsetDecoder;
import java.nio.charset.CharsetEncoder;

public class NativeCharsetAccessorDomainsProbe {
    static int effects;
    static SynchronizedProbe retained;
    Probe held;

    NativeCharsetAccessorDomainsProbe(Probe value) {
        held = value;
    }

    String escapedName() {
        return held.name();
    }

    static class Probe extends Charset {
        int changes;

        Probe(String name) { super(name, null); }
        void bump() { changes++; }

        // These factories are test-only subclass requirements, never invoked.
        public boolean contains(Charset value) {
            throw new IllegalStateException("unexpected contains");
        }
        public CharsetEncoder newEncoder() {
            throw new IllegalStateException("unexpected encoder");
        }
        public CharsetDecoder newDecoder() {
            throw new IllegalStateException("unexpected decoder");
        }
    }

    static class Frozen extends Charset {
        Frozen(String name) { super(name, null); }

        public boolean contains(Charset value) {
            throw new IllegalStateException("unexpected contains");
        }
        public CharsetEncoder newEncoder() {
            throw new IllegalStateException("unexpected encoder");
        }
        public CharsetDecoder newDecoder() {
            throw new IllegalStateException("unexpected decoder");
        }
    }

    static class Collision extends Charset {
        Collision(String name) { super(name, null); }

        // An ordinary Java method, distinct from inherited final toString().
        String to_string() { return "ordinary method"; }

        public boolean contains(Charset value) {
            throw new IllegalStateException("unexpected contains");
        }
        public CharsetEncoder newEncoder() {
            throw new IllegalStateException("unexpected encoder");
        }
        public CharsetDecoder newDecoder() {
            throw new IllegalStateException("unexpected decoder");
        }
    }

    static class SynchronizedProbe extends Charset {
        int changes;
        SynchronizedProbe(String name) { super(name, null); }
        void bump() { changes++; }
        public boolean contains(Charset value) {
            throw new IllegalStateException("unexpected contains");
        }
        public CharsetEncoder newEncoder() {
            throw new IllegalStateException("unexpected encoder");
        }
        public CharsetDecoder newDecoder() {
            throw new IllegalStateException("unexpected decoder");
        }
    }

    static Probe next(Probe value) {
        effects++;
        return value;
    }

    static Probe checked(Probe value, boolean fail) throws IllegalStateException {
        effects++;
        if (fail) throw new IllegalStateException("receiver");
        return value;
    }

    public static int run() {
        String first = new String("x-shared");
        String second = new String("x-shared");
        if (first == second) return 1;

        Probe mutable = new Probe(first);
        Frozen immutable = new Frozen(second);
        if (mutable.name() != first || mutable.toString() != first) return 2;
        if (immutable.name() != second || immutable.toString() != second) return 3;
        if (mutable.name() == immutable.name()) return 4;

        mutable.bump();
        if (mutable.changes != 1 || mutable.name() != first) return 5;
        NativeCharsetAccessorDomainsProbe holder = new NativeCharsetAccessorDomainsProbe(mutable);
        if (holder.held.name() != first || holder.held.toString() != first) return 6;
        String escaped = holder.escapedName();
        holder.held = new Probe(new String("x-replacement"));
        mutable.bump();
        if (mutable.changes != 2 || escaped != first) return 7;
        if (holder.held.name() == escaped) return 8;

        effects = 0;
        if (next(mutable).toString() != first || effects != 1) return 9;
        try { next(null).name(); return 10; }
        catch (NullPointerException expected) {
            if (effects != 2) return 11;
        }

        String collisionName = new String("x-collision");
        Collision collision = new Collision(collisionName);
        if (collision.toString() != collisionName) return 12;
        if (collision.to_string() != "ordinary method") return 13;

        effects = 0;
        if (checked(mutable, false).name() != first || effects != 1) return 14;
        try { checked(null, true).toString(); return 15; }
        catch (IllegalStateException expected) { if (effects != 2) return 16; }
        try { checked(null, false).name(); return 17; }
        catch (NullPointerException expected) { if (effects != 3) return 18; }
        String inlineName = new String("x-inline");
        if (new Probe(inlineName).name() != inlineName) return 19;
        if (new Frozen(inlineName).toString() != inlineName) return 20;

        retained = new SynchronizedProbe(first);
        retained.bump();
        if (retained.changes != 1 || retained.name() != first) return 21;
        if (retained.toString() != first) return 22;
        retained = null;
        if (String.valueOf(collision) != collisionName) return 23;
        if (String.valueOf(immutable) != second) return 24;
        return 0;
    }

    public static void main(String[] args) {
        int observed = run();
        if (observed != 0) throw new IllegalStateException("accessor domains " + observed);
        System.out.println(0);
    }
}
