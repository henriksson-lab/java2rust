package child;
import static right.Constants.VALUE;
public class Child extends parent.Parent {
    public int childField = VALUE;
    public Child(int VALUE) { super(VALUE); }
    public static void main(String[] args) {
        Child child = new Child(99);
        System.out.println(child.parentField);
        System.out.println(child.childField);
        System.out.println(child.arg);
    }
}
