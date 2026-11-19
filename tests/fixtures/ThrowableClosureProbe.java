import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

public final class ThrowableClosureProbe {
    static int nullCalls;

    static final class Group {
        final Map<String, String> options = new LinkedHashMap<>();
    }

    static class MissingItems extends Exception {
        final List<Object> missing;
        MissingItems(String message, List<Object> missing) {
            super(message);
            this.missing = missing;
        }
        List<Object> getMissing() { return missing; }
    }

    static final class SpecificMissing extends MissingItems {
        SpecificMissing(String message, List<Object> missing) {
            super(message, missing);
        }
    }

    static final class OtherMissing extends MissingItems {
        OtherMissing(String message, List<Object> missing) {
            super(message, missing);
        }
    }

    static void check(boolean condition, String label) {
        if (!condition) throw new AssertionError(label);
    }

    static void rethrow(MissingItems original) throws MissingItems {
        try {
            throw original;
        } catch (MissingItems caught) {
            check(caught == original, "typed catch keeps original");
            throw caught;
        }
    }

    static MissingItems nullThrowable() {
        nullCalls++;
        return null;
    }

    public static void main(String[] args) throws Exception {
        Group group = new Group();
        group.options.put("first", "one");
        List<Object> missing = new ArrayList<>();
        missing.add(group);
        SpecificMissing original = new SpecificMissing("missing", missing);
        MissingItems base = original;
        check(base.getMissing() == missing, "constructor and getter keep list alias");
        check(base.getMissing().get(0) == group, "list keeps Group alias");
        MissingItems recovered = null;
        try {
            rethrow(original);
        } catch (MissingItems caught) {
            recovered = caught;
        }
        check(recovered == original, "catch and rethrow keep original identity");
        check(recovered instanceof SpecificMissing, "catch preserves dynamic subtype");
        SpecificMissing typed = (SpecificMissing) recovered;
        check(typed == original, "positive subtype cast keeps original");
        boolean negative = false;
        try {
            OtherMissing wrong = (OtherMissing) (Object) recovered;
            throw new AssertionError(wrong);
        } catch (ClassCastException expected) {
            negative = true;
        }
        check(negative, "unrelated source subtype cast fails");

        Exception wrapper = new Exception(recovered);
        check(wrapper != recovered, "wrapping constructor creates distinct wrapper");
        check(wrapper.getCause() == original, "wrapper cause is original source exception");
        MissingItems cause = (MissingItems) wrapper.getCause();
        check(cause.getMissing() == missing, "cause recovery keeps original list");
        group.options.put("second", "two");
        check(((Group) cause.getMissing().get(0)).options.get("second").equals("two"),
                "original Group mutation visible through cause");
        ((Group) cause.getMissing().get(0)).options.put("third", "three");
        check(group.options.get("third").equals("three"), "cause Group mutation visible through original");
        missing.add("later");
        check(cause.getMissing().size() == 2, "original list mutation visible through cause");
        cause.getMissing().remove(1);
        check(missing.size() == 1, "cause list mutation visible through original");

        Exception suppressed = new Exception("suppressed");
        wrapper.getCause().addSuppressed(suppressed);
        check(original.getSuppressed().length == 1, "suppressed state aliases original");
        check(original.getSuppressed()[0] == suppressed, "suppressed identity retained");
        Exception secondSuppressed = new Exception("second suppressed");
        original.addSuppressed(secondSuppressed);
        check(wrapper.getCause().getSuppressed().length == 2, "later suppressed mutation visible through cause");
        check(wrapper.getCause().getSuppressed()[1] == secondSuppressed, "later suppressed identity retained");
        check(new Exception("same") != new Exception("same"), "equal-message native exceptions are distinct");
        check(new SpecificMissing("missing", missing) != original, "equal-message source exceptions are distinct");

        boolean nullThrown = false;
        try {
            throw nullThrowable();
        } catch (NullPointerException expected) {
            nullThrown = true;
        }
        check(nullThrown && nullCalls == 1, "null throw evaluates operand exactly once before NPE");
        check((MissingItems) null == null, "null source exception cast stays null");
        System.out.println("throwable-closure: OK");
    }
}
