import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

public class CanonicalRawListCopyProbe {
    static final class Cell {
        int value;
        Cell(int value) { this.value = value; }
    }
    static final class Holder {
        List values;
        Holder(List source) { values = new ArrayList(source); }
        List values() { return values; }
    }
    List<Object> typed = new ArrayList<>();
    List<Object> view() { return Collections.unmodifiableList(typed); }
    public static int run() {
        CanonicalRawListCopyProbe owner = new CanonicalRawListCopyProbe();
        Cell cell = new Cell(7);
        String text = new String("value");
        owner.typed.add(cell);
        owner.typed.add(text);
        owner.typed.add(null);
        List raw = owner.view();
        Holder holder = new Holder(raw);
        List copied = holder.values();
        if (copied == raw) return 1;
        if (copied.size() != 3 || raw.size() != 3) return 2;
        if (copied.get(0) != cell || copied.get(1) != text || copied.get(2) != null) return 3;
        cell.value = 19;
        if (cell.value != 19 || copied.get(0) != cell) return 4;
        copied.add(null);
        if (copied.size() != 4 || raw.size() != 3 || owner.typed.size() != 3) return 5;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
