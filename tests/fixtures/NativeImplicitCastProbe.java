package castorigin;

import java.nio.ByteBuffer;

public class NativeImplicitCastProbe {
    static int textCalls;
    private static class WrongInput {
        @Override public String toString() { textCalls++; return "must-not-be-called"; }
    }
    static byte[] bytes(Object value) { return (byte[]) value; }
    static char[] chars(Object value) { return (char[]) value; }
    static ByteBuffer buffer(int kind) {
        ByteBuffer value = kind < 2 ? ByteBuffer.allocate(1) : ByteBuffer.allocateDirect(1);
        if (kind % 2 != 0) value = value.asReadOnlyBuffer();
        return value;
    }
    public static int run() {
        if (bytes(null) != null || chars(null) != null) return 1;
        byte[] source = new byte[] {3, 4};
        Object erased = source;
        byte[] alias = bytes(erased);
        if (alias != source) return 2;
        alias[0] = 9;
        if (source[0] != 9) return 3;
        WrongInput wrong = new WrongInput();
        String name = "castorigin.NativeImplicitCastProbe$WrongInput";
        try { bytes(wrong); return 4; }
        catch (ClassCastException expected) {
            if (!expected.getMessage().equals("class " + name + " cannot be cast to class [B (" + name + " is in unnamed module of loader 'app'; [B is in module java.base of loader 'bootstrap')")) return 5;
        }
        try { chars(wrong); return 6; }
        catch (ClassCastException expected) {
            if (!expected.getMessage().equals("class " + name + " cannot be cast to class [C (" + name + " is in unnamed module of loader 'app'; [C is in module java.base of loader 'bootstrap')")) return 7;
        }
        try { bytes(new char[0]); return 8; }
        catch (ClassCastException expected) {
            if (!expected.getMessage().equals("class [C cannot be cast to class [B ([C and [B are in module java.base of loader 'bootstrap')")) return 9;
        }
        try { chars(new int[0]); return 10; }
        catch (ClassCastException expected) {
            if (!expected.getMessage().equals("class [I cannot be cast to class [C ([I and [C are in module java.base of loader 'bootstrap')")) return 11;
        }
        if (textCalls != 0) return 12;
        for (int kind = 0; kind < 4; kind++) {
            Object value = buffer(kind);
            if (value instanceof byte[] || value instanceof char[]) return 13;
            String bufferName;
            if (kind == 0) bufferName = "java.nio.HeapByteBuffer";
            else if (kind == 1) bufferName = "java.nio.HeapByteBufferR";
            else if (kind == 2) bufferName = "java.nio.DirectByteBuffer";
            else bufferName = "java.nio.DirectByteBufferR";
            try { bytes(value); return 14; }
            catch (ClassCastException expected) {
                if (!expected.getMessage().equals("class " + bufferName + " cannot be cast to class [B (" + bufferName + " and [B are in module java.base of loader 'bootstrap')")) return 15;
            }
        }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
