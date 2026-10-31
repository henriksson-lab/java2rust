import java.util.HashMap;
import java.util.function.Supplier;

public class BoxedNumberNominalOracle {
    @SuppressWarnings("removal")
    public static void main(String[] args) {
        Number[] values = {Byte.valueOf((byte)-7), Short.valueOf((short)255), Integer.valueOf(65537),
            Long.valueOf(Long.MAX_VALUE), Float.valueOf(1.25f), Double.valueOf(-0.0)};
        Class<?>[] kinds = {Byte.class, Short.class, Integer.class, Long.class, Float.class, Double.class};
        for (Number value : values) {
            System.out.println(value.getClass().getName() + ":" + value.longValue() + ":" + value.hashCode());
            for (Class<?> kind : kinds) {
                boolean caught = false;
                Object recovered = null;
                try { recovered = kind.cast(value); } catch (ClassCastException expected) { caught = true; }
                System.out.println(kind.isInstance(value) + ":" + caught + ":" + (recovered == value));
            }
            for (Number other : values) System.out.println(value.equals(other));
            System.out.println(value.equals(null));
        }
        System.out.println(Byte.valueOf((byte)-128) == Byte.valueOf((byte)-128));
        System.out.println(Short.valueOf((short)127) == Short.valueOf((short)127));
        System.out.println(Integer.valueOf(-128) == Integer.valueOf(-128));
        System.out.println(Long.valueOf(127) == Long.valueOf(127));
        System.out.println(Float.valueOf(1.25f) != Float.valueOf(1.25f));
        System.out.println(Double.valueOf(-0.0) != Double.valueOf(-0.0));
        System.out.println(new Byte((byte)1) != Byte.valueOf((byte)1));
        System.out.println(new Short((short)1) != Short.valueOf((short)1));
        System.out.println(new Integer(1) != Integer.valueOf(1));
        System.out.println(new Long(1) != Long.valueOf(1));
        System.out.println(new Float(1.25f) != Float.valueOf(1.25f));
        System.out.println(new Double(1.25) != Double.valueOf(1.25));
        Long owner = new Long(1000);
        Number view = owner;
        Supplier<Number> escape = () -> view;
        Number later = escape.get();
        System.out.println((Long)later == owner && later == view);
        System.out.println(owner.equals(view));
        System.out.println(owner.equals(later));
        HashMap<Long,Integer> longs = new HashMap<>();
        longs.put(owner, 1); longs.put(new Long(1000), 2);
        System.out.println(longs.size() + ":" + longs.get(owner));
        HashMap<Double,Integer> doubles = new HashMap<>();
        doubles.put(Double.valueOf(-0.0), 1); doubles.put(Double.valueOf(0.0), 2);
        doubles.put(Double.valueOf(Double.NaN), 3);
        doubles.put(Double.valueOf(Double.longBitsToDouble(0x7ff0000000000001L)), 4);
        System.out.println(doubles.size() + ":" + doubles.get(Double.valueOf(-0.0)) + ":" + doubles.get(Double.valueOf(0.0)) + ":" + doubles.get(Double.valueOf(Double.NaN)));
        HashMap<Float,Integer> floats = new HashMap<>();
        floats.put(Float.valueOf(-0.0f), 1); floats.put(Float.valueOf(0.0f), 2);
        floats.put(Float.valueOf(Float.NaN), 3);
        floats.put(Float.valueOf(Float.intBitsToFloat(0x7f800001)), 4);
        System.out.println(floats.size() + ":" + floats.get(Float.valueOf(-0.0f)) + ":" + floats.get(Float.valueOf(0.0f)) + ":" + floats.get(Float.valueOf(Float.NaN)));
    }
}
