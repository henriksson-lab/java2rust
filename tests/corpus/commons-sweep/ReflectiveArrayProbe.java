import java.lang.reflect.Array;

public class ReflectiveArrayProbe {
    private static Object grow(Object array, Class<?> component) {
        if (array != null) {
            int length = Array.getLength(array);
            Object result = Array.newInstance(array.getClass().getComponentType(), length + 1);
            System.arraycopy(array, 0, result, 0, length);
            return result;
        }
        return Array.newInstance(component, 1);
    }
    public static int run() {
        int[] original = new int[] {3, 4};
        int[] copy = (int[]) grow(original, Integer.TYPE);
        if (copy == original || copy.length != 3 || copy[0] != 3 || copy[1] != 4 || copy[2] != 0) return 1;
        copy[0] = 9;
        if (original[0] != 3) return 2;
        byte[] bytes = (byte[]) grow(new byte[] {-1, 2}, Byte.TYPE);
        if (bytes.length != 3 || bytes[0] != -1 || bytes[2] != 0) return 3;
        int[] fresh = (int[]) grow(null, Integer.TYPE);
        if (fresh.length != 1 || fresh[0] != 0) return 4;
        String[] text = (String[]) grow(new String[] {"a"}, Object.class);
        if (text.length != 2 || !text[0].equals("a") || text[1] != null) return 5;
        Object[] covariant = text;
        try { covariant[0] = Integer.valueOf(7); return 6; } catch (ArrayStoreException expected) { }
        try { grow("not an array", String.class); return 7; } catch (IllegalArgumentException expected) { }
        try { grow(null, null); return 8; } catch (NullPointerException expected) { }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
