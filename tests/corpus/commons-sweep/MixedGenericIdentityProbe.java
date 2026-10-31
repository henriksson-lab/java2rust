import java.util.ArrayList;
import java.util.List;

public class MixedGenericIdentityProbe {
    static <T> T identity(T value) { return value; }
    static <U> U relay(U value) { return identity(value); }
    static class Leaf { int value; }
    static int[] array(int[] value) { return relay(value); }
    static Leaf leaf(Leaf value) { return identity(value); }
    static CharSequence text(CharSequence value) { return identity(value); }
    static List<String> list(List<String> value) { return identity(value); }
    static class Holder {
        final Leaf leaf;
        final int[] array;
        Holder(Leaf leaf, int[] array) {
            this.leaf = identity(leaf);
            this.array = identity(array);
        }
    }
    public static int run() {
        int[] values = new int[] {1, 2};
        int[] copy = array(values);
        copy[0] = 7;
        if (copy != values || values[0] != 7) return 1;
        Leaf original = new Leaf();
        Leaf alias = leaf(original);
        alias.value = 9;
        if (alias != original || original.value != 9) return 2;
        List<String> items = new ArrayList<>();
        List<String> other = list(items);
        other.add("first");
        if (other != items || items.size() != 1) return 3;
        StringBuilder builder = new StringBuilder("a");
        CharSequence view = text(builder);
        builder.append("b");
        if (view != builder || view.length() != 2) return 4;
        StringBuilder different = new StringBuilder("ab");
        if (view == different) return 7;
        StringBuffer buffer = new StringBuffer("ab");
        CharSequence bufferView = text(buffer);
        buffer.append("c");
        if (bufferView != buffer || bufferView.length() != 3) return 8;
        Holder holder = new Holder(original, values);
        holder.leaf.value = 11;
        holder.array[1] = 13;
        if (original.value != 11 || values[1] != 13) return 5;
        Leaf empty = identity(null);
        if (empty != null) return 6;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
