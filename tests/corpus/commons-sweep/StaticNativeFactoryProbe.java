import java.nio.ByteBuffer;
class FactoryReceiverHolder {
    final ByteBuffer ByteBuffer;
    FactoryReceiverHolder(ByteBuffer value) { ByteBuffer = value; }
}
public class StaticNativeFactoryProbe {
    static int order;
    static ByteBuffer receiver() { order = order * 10 + 1; return null; }
    static ByteBuffer throwingReceiver() { order = order * 10 + 1; throw new IllegalStateException("before arguments"); }
    static byte[] bytes() { order = order * 10 + 2; return new byte[]{1,2}; }
    public static int run() {
        order = 0;
        ByteBuffer fromExpression = receiver().wrap(bytes());
        if (order != 12 || fromExpression.capacity() != 2 || fromExpression.array()[1] != 2) return 1;
        ByteBuffer absent = null;
        order = 0;
        ByteBuffer fromValue = absent.wrap(bytes());
        if (order != 2 || fromValue.remaining() != 2) return 2;
        order = 0;
        try { throwingReceiver().wrap(bytes()); return 3; }
        catch (IllegalStateException expected) {
            if (order != 1 || !expected.getMessage().equals("before arguments")) return 4;
        }
        FactoryReceiverHolder holder = new FactoryReceiverHolder(null);
        order = 0;
        ByteBuffer throughField = holder.ByteBuffer.wrap(bytes());
        if (order != 2 || throughField.remaining() != 2) return 5;
        FactoryReceiverHolder absentHolder = null;
        order = 0;
        try { absentHolder.ByteBuffer.wrap(bytes()); return 6; }
        catch (NullPointerException expected) { if (order != 0) return 7; }
        order = 0;
        ByteBuffer qualified = java.nio.ByteBuffer.wrap(bytes());
        if (order != 2 || qualified.capacity() != 2) return 8;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
