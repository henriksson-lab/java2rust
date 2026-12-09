package acceptance;

import org.apache.commons.lang3.mutable.Mutable;
import org.apache.commons.lang3.mutable.MutableObject;

public final class MutableObjectNullIngressOracle {
    public static void main(String[] args) {
        MutableObject<String> owner = new MutableObject<>(null);
        System.out.println("constructor|" + (owner.getValue() == null) + "|" + owner.hashCode());
        String token = new String("value");
        owner.setValue(token);
        System.out.println("class-store|" + (owner.getValue() == token));
        Mutable<String> view = owner;
        view.setValue(null);
        System.out.println("interface-clear|" + (owner.getValue() == null) + "|" + (view.getValue() == null));
        view.setValue(token);
        owner.setValue(null);
        System.out.println("class-clear|" + (owner.getValue() == null) + "|" + (view.getValue() == null));
    }
}
