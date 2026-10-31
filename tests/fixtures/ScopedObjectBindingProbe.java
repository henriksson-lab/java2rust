class ObjectScopedCell<Object> {
    Object value;
    ObjectScopedCell(Object value) { this.value = value; }
    Object retained() { return value; }
}
class ObjectScopedConstructor {
    int marker;
    <Object> ObjectScopedConstructor(Object value) { marker = 7; }
}
public class ScopedObjectBindingProbe {
    static <Object> Object same(Object Object) { return Object; }
    static int run() {
        ObjectScopedCell<String> cell = new ObjectScopedCell<>("retained");
        String result = same(cell.retained());
        if (!result.equals("retained")) return 1;
        ObjectScopedConstructor value = new ObjectScopedConstructor(result);
        if (value.marker != 7) return 2;
        java.lang.Object platform = same(Integer.valueOf(3));
        if (!platform.equals(Integer.valueOf(3))) return 3;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
