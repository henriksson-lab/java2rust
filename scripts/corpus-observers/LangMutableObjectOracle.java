package acceptance;

import java.io.Serializable;
import org.apache.commons.lang3.mutable.Mutable;
import org.apache.commons.lang3.mutable.MutableObject;

public final class LangMutableObjectOracle {
    private static final class Payload {
        private final int key;
        private int equalsCalls;
        private int hashCalls;
        private int displayCalls;

        Payload(int key) {
            this.key = key;
        }

        @Override public boolean equals(Object other) {
            equalsCalls++;
            return other instanceof Payload && ((Payload) other).key == key;
        }

        @Override public int hashCode() {
            hashCalls++;
            return key * 17;
        }

        @Override public String toString() {
            displayCalls++;
            return "payload-" + key;
        }
    }

    private static final class Reentrant {
        private MutableObject<Object> owner;

        @Override public int hashCode() {
            owner.setValue(null);
            return 29;
        }

        @Override public String toString() {
            owner.setValue(null);
            return null;
        }
    }

    private static final class Child extends MutableObject<Payload> {
        private int gets;
        private int sets;

        @Override public Payload getValue() {
            gets++;
            return super.getValue();
        }

        @Override public void setValue(Payload value) {
            sets++;
            super.setValue(value);
        }
    }

    public static void main(String[] args) {
        Payload one = new Payload(3);
        Payload equivalent = new Payload(3);
        Payload other = new Payload(9);
        MutableObject<Payload> owner = new MutableObject<>();
        MutableObject<Payload> nullable = new MutableObject<>(null);
        Mutable<Payload> alias = owner;
        Object objectAlias = owner;
        System.out.println("nulls|" + (owner.getValue() == null) + "|" + owner.equals(nullable)
                + "|" + owner.equals(null) + "|" + owner.hashCode() + "|" + owner.toString());
        alias.setValue(one);
        System.out.println("alias|" + (owner.getValue() == one) + "|" + (alias.getValue() == one)
                + "|" + (alias == owner) + "|" + (objectAlias == owner)
                + "|" + (owner instanceof Serializable));
        MutableObject<Payload> second = new MutableObject<>(equivalent);
        System.out.println("equals|" + owner.equals(owner) + "|" + owner.equals(second)
                + "|" + owner.equals(new MutableObject<>(other))
                + "|" + owner.equals("different class") + "|" + one.equalsCalls);
        System.out.println("virtual|" + owner.hashCode() + "|" + owner.toString()
                + "|" + one.hashCalls + "|" + one.displayCalls);
        Child child = new Child();
        Mutable<Payload> childView = child;
        childView.setValue(one);
        System.out.println("child|" + (childView.getValue() == one) + "|" + child.gets + "|" + child.sets
                + "|" + owner.equals(child) + "|" + child.equals(owner));
        Child sibling = new Child();
        sibling.setValue(equivalent);
        System.out.println("child-equals|" + child.equals(sibling) + "|" + child.equals(child)
                + "|" + one.equalsCalls);
        alias.setValue(null);
        System.out.println("reset|" + (owner.getValue() == null) + "|" + owner.equals(nullable)
                + "|" + (second.getValue() == equivalent) + "|" + owner.toString());
        MutableObject<Object> wide = new MutableObject<Object>(equivalent);
        System.out.println("same-class|" + second.equals(wide) + "|" + wide.equals(second)
                + "|" + (wide.getValue() == equivalent) + "|" + second.getClass().equals(wide.getClass()));
        Reentrant payload = new Reentrant();
        MutableObject<Object> held = new MutableObject<Object>(payload);
        payload.owner = held;
        int reentrantHash = held.hashCode();
        boolean hashCleared = held.getValue() == null;
        held.setValue(payload);
        String reentrantText = held.toString();
        System.out.println("reentry|" + reentrantHash + "|" + hashCleared + "|"
                + (reentrantText == null) + "|" + (held.getValue() == null));
        System.out.println("marker|" + (((Object) one) instanceof Serializable)
                + "|" + (((Object) null) instanceof Serializable));
    }
}
