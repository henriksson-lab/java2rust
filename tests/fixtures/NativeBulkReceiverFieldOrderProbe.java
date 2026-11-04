import java.util.*;
public class NativeBulkReceiverFieldOrderProbe {
    List<String> destination = new ArrayList<>();
    List<String> replacement = new ArrayList<>();
    static List<String> reset(NativeBulkReceiverFieldOrderProbe owner) {
        owner.destination = owner.replacement;
        return Collections.singletonList("x");
    }
    public static void main(String[] args) {
        NativeBulkReceiverFieldOrderProbe owner = new NativeBulkReceiverFieldOrderProbe();
        List<String> old = owner.destination;
        boolean changed = owner.destination.addAll(reset(owner));
        System.out.println("changed:" + changed);
        System.out.println("old:" + old.size());
        System.out.println("new:" + owner.destination.size());
        System.out.println("replacement:" + (owner.destination == owner.replacement));
    }
}
