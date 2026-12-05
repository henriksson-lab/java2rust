package bufferoriginal;

import java.nio.ByteBuffer;

public class NativeByteBufferOriginalProbe {
    static ByteBuffer buffer(int kind) {
        ByteBuffer value;
        if (kind < 2) value = ByteBuffer.wrap(new byte[] {-128, -1, 0, 3});
        else {
            value = ByteBuffer.allocateDirect(4);
            value.putInt(0x80ff0003);
            value.flip();
        }
        if (kind % 2 != 0) value = value.asReadOnlyBuffer();
        value.position(1);
        return value;
    }
    public static int run() {
        for (int kind = 0; kind < 4; kind++) {
            ByteBuffer source = buffer(kind);
            Object first = source;
            Object second = source;
            if (first != second || first != source) return 1;
            ByteBuffer recovered = (ByteBuffer) second;
            if (recovered != source) return 2;
            recovered.position(2);
            if (source.position() != 2) return 3;
            source.position(1);
            String className;
            if (kind == 0) className = "java.nio.HeapByteBuffer";
            else if (kind == 1) className = "java.nio.HeapByteBufferR";
            else if (kind == 2) className = "java.nio.DirectByteBuffer";
            else className = "java.nio.DirectByteBufferR";
            if (!first.getClass().getName().equals(className)) return 4;
            if (!first.toString().equals(className + "[pos=1 lim=4 cap=4]")) return 5;
            if (first.hashCode() != 32673) return 6;
            if (!first.equals(second) || first.equals(null) || first.equals(new Object())) return 7;
            for (int otherKind = 0; otherKind < 4; otherKind++) {
                Object other = buffer(otherKind);
                if (first == other || !first.equals(other) || !other.equals(first)) return 8;
                if (first.hashCode() != other.hashCode()) return 9;
            }
            ByteBuffer duplicate = source.duplicate();
            Object duplicateObject = duplicate;
            if (first == duplicateObject || !first.equals(duplicateObject)) return 10;
            duplicate.position(2);
            if (source.position() != 1 || first.equals(duplicateObject)) return 11;
            if (duplicateObject.hashCode() != 1054) return 12;
            ByteBuffer slice = source.slice();
            Object sliceObject = slice;
            if (first == sliceObject || !first.equals(sliceObject)) return 13;
            if (!sliceObject.toString().equals(className + "[pos=0 lim=3 cap=3]")) return 14;
            Object readOnly = source.asReadOnlyBuffer();
            if (first == readOnly || !first.equals(readOnly)) return 15;
            if (source.position() != 1 || source.limit() != 4) return 16;
            source.position(4);
            if (first.hashCode() != 1) return 17;
            if (!first.toString().equals(className + "[pos=4 lim=4 cap=4]")) return 18;
            if (first.equals(sliceObject)) return 19;
        }
        byte[] backing = new byte[] {-128, -1, 0, 3};
        ByteBuffer heap = ByteBuffer.wrap(backing);
        ByteBuffer view = heap.asReadOnlyBuffer();
        Object erasedHeap = heap;
        Object erasedView = view;
        int before = erasedHeap.hashCode();
        backing[0] = 9;
        if (!erasedHeap.equals(erasedView) || erasedHeap.hashCode() != erasedView.hashCode()) return 20;
        if (erasedHeap.hashCode() == before) return 21;
        if (heap.position() != 0 || view.position() != 0) return 22;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
