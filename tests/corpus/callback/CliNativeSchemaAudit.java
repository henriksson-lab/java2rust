package clinativeschema;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
class Item {
    int value;
    Item(int value) { this.value=value; }
}
public class CliNativeSchemaAudit {
    static java.lang.String strip(java.lang.String value) { return value; }
    static int take(Item value) { return value.value; }
    public static int run() {
        java.lang.String token="abcd";
        java.lang.String nested=strip(token.substring(1,3));
        if (!"bc".equals(nested)) return 1;
        Item value=new Item(7);
        List<Item> values=new ArrayList<>();
        values.add(value);
        Iterator<Item> iterator=values.iterator();
        if (!iterator.hasNext() || take(iterator.next())!=7 || iterator.hasNext()) return 2;
        value.value=9;
        Iterator<Item> again=values.iterator();
        Item alias=again.next();
        if (alias!=value || alias.value!=9) return 3;
        alias.value=11;
        if (value.value!=11) return 4;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
