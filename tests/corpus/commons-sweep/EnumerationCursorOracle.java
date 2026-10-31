import java.util.ArrayList;
import java.util.Collections;
import java.util.Enumeration;
import java.util.Iterator;
import java.util.List;
public class EnumerationCursorOracle {
    public static void main(String[] args) {
        List<String> values = new ArrayList<String>();
        values.add("first"); values.add(null); values.add("last");
        Enumeration<String> cursor = Collections.enumeration(values);
        Enumeration<String> alias = cursor;
        System.out.println(cursor == alias);
        System.out.println(cursor.hasMoreElements());
        System.out.println(alias.hasMoreElements());
        values.set(0, "late");
        System.out.println(cursor.nextElement());
        System.out.println(alias.nextElement() == null);
        Iterator<String> adapter = cursor.asIterator();
        Iterator<String> other = cursor.asIterator();
        System.out.println(adapter != other);
        System.out.println((Object) adapter != cursor);
        System.out.println(adapter.hasNext());
        values.set(2, "updated");
        System.out.println(other.next());
        System.out.println(adapter.hasNext());
        System.out.println(cursor.hasMoreElements());
        try { alias.nextElement(); System.out.println("bad-next"); }
        catch (java.util.NoSuchElementException expected) { System.out.println("exhausted"); }
        try { adapter.remove(); System.out.println("bad-remove"); }
        catch (UnsupportedOperationException expected) { System.out.println("unsupported-remove"); }
        Enumeration<String> empty = Collections.emptyEnumeration();
        System.out.println(empty.hasMoreElements());
        try { empty.nextElement(); System.out.println("bad-empty"); }
        catch (java.util.NoSuchElementException expected) { System.out.println("empty-exhausted"); }
        try { Collections.enumeration((List<String>)null); System.out.println("bad-null"); }
        catch (NullPointerException expected) { System.out.println("null-collection"); }
        Enumeration<String> changed = Collections.enumeration(values);
        values.add("extra");
        try { changed.nextElement(); System.out.println("bad-modification"); }
        catch (java.util.ConcurrentModificationException expected) { System.out.println("modified"); }
    }
}
