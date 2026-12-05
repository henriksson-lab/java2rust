import java.nio.ByteBuffer;
import java.util.HashMap;
import java.util.Map;

public class NativeFacadeBorrowProbe {
    static int events;
    static int mark(int value) { events = events * 10 + value; return value; }
    static int inspect(int before, ByteBuffer view, int after) {
        if (before != 1 || after != 2 || events != 12) return -9;
        if (view == null) return -1;
        return view.remaining() + (view.isDirect() ? 100 : 0)
            + (view.isReadOnly() ? 1000 : 0);
    }
    static int nested(ByteBuffer view) {
        events = 0;
        return inspect(mark(1), view, mark(2));
    }
    static int requiredRemaining(ByteBuffer value) { return value.remaining(); }
    static int fromMap(Map<String, java.nio.ByteBuffer> values) {
        return requiredRemaining(values.get("key"));
    }
    public static int run() {
        byte[] backing = new byte[] {1, 2, 3, 4};
        ByteBuffer heap = ByteBuffer.wrap(backing);
        heap.position(1);
        events = 0;
        if (inspect(mark(1), heap.asReadOnlyBuffer(), mark(2)) != 1003) return 1;
        if (heap.position() != 1 || backing[1] != 2) return 2;
        events = 0;
        if (inspect(mark(1), ByteBuffer.allocateDirect(4), mark(2)) != 104) return 3;
        events = 0;
        if (inspect(mark(1), heap, mark(2)) != 3) return 4;
        if (nested(heap) != 3 || heap.position() != 1) return 5;
        if (nested(null) != -1) return 6;
        events = 0;
        if (inspect(mark(1), null, mark(2)) != -1) return 7;
        try {
            events = 0;
            inspect(mark(1), ByteBuffer.allocateDirect(-1), mark(2));
            return 8;
        } catch (IllegalArgumentException expected) {
            if (events != 1) return 9;
        }
        Map<String, java.nio.ByteBuffer> values = new HashMap<>();
        values.put("key", heap);
        if (fromMap(values) != 3) return 10;
        heap.position(2);
        if (fromMap(values) != 2 || values.get("key") != heap) return 11;
        ByteBuffer replacement = ByteBuffer.allocate(2);
        values.put("key", replacement);
        if (fromMap(values) != 2 || heap.position() != 2) return 12;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
