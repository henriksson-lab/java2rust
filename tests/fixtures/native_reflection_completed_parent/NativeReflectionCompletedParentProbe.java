import java.util.ArrayList;
import java.util.List;

public class NativeReflectionCompletedParentProbe {
    public interface API {
        int value();
        List<String> getTokens();
    }

    public static abstract class Base implements API {
        private Object options;
        private int count;

        public Object getBaseOptions() { return options; }
        public void setBaseOptions(Object value) { options = value; }
        public int bump() { return ++count; }
        public int getCount() { return count; }
        public int dispatch() { return value(); }
    }

    public static class Child extends Base {
        private Object options;
        private final List<String> tokens = new ArrayList<>();

        public Child() { }
        public Object getChildOptions() { return options; }
        public void setChildOptions(Object value) { options = value; }
        @Override public int value() { return 100 + getCount(); }
        @Override public List<String> getTokens() { return tokens; }
    }

    public static class ImplicitChild extends Base {
        private Object options;
        private final List<String> tokens = new ArrayList<>();

        public Object getChildOptions() { return options; }
        public void setChildOptions(Object value) { options = value; }
        @Override public int value() { return 100 + getCount(); }
        @Override public List<String> getTokens() { return tokens; }
    }

    static int castEvents;
    static final IllegalStateException castFailure = new IllegalStateException("cast-source");

    static Object checkedObject(Child value, int mode) throws IllegalStateException {
        castEvents++;
        if (mode == 2) throw castFailure;
        return mode == 0 ? null : value;
    }

    public static int run() throws Exception {
        Child ordinary = new Child();
        Object object = Class.forName("NativeReflectionCompletedParentProbe$Child")
                .getConstructor().newInstance();
        Object secondObject = Child.class.getConstructor().newInstance();
        Child child = (Child) object;
        Child second = (Child) secondObject;
        Base parent = (Base) object;
        API api = (API) object;
        Base directParent = child;
        API throughParent = directParent;
        API parentCast = (API) parent;
        Object erasedParent = parent;
        Object erasedAPI = api;
        if (ordinary == child || ordinary == second || child == second) return 1;
        if (object != child || object != parent || object != api || object != throughParent
                || object != parentCast || object != erasedParent || object != erasedAPI) return 2;
        if (object.getClass() != Child.class || parent.getClass() != Child.class
                || api.getClass() != Child.class || ordinary.getClass() != Child.class) return 3;
        if (object.hashCode() != child.hashCode() || object.hashCode() != parent.hashCode()
                || object.hashCode() != api.hashCode() || object.hashCode() != throughParent.hashCode()) return 4;
        if (!object.equals(erasedParent) || !erasedAPI.equals(child) || object.equals(secondObject)) return 5;

        if (parent.getBaseOptions() != null || child.getChildOptions() != null
                || ordinary.getBaseOptions() != null || ordinary.getChildOptions() != null) return 6;
        Object baseMarker = new String("base");
        Object childMarker = new String("child");
        parent.setBaseOptions(baseMarker);
        child.setChildOptions(childMarker);
        if (child.getBaseOptions() != baseMarker || directParent.getBaseOptions() != baseMarker
                || child.getChildOptions() != childMarker || child.getBaseOptions() == child.getChildOptions()) return 7;
        child.setChildOptions(null);
        if (parent.getBaseOptions() != baseMarker || child.getChildOptions() != null) return 8;
        child.setChildOptions(childMarker);
        parent.setBaseOptions(null);
        if (child.getBaseOptions() != null || child.getChildOptions() != childMarker) return 9;
        if (ordinary.getBaseOptions() != null || ordinary.getChildOptions() != null
                || second.getBaseOptions() != null || second.getChildOptions() != null) return 10;

        List<String> tokens = child.getTokens();
        if (tokens == null || tokens != api.getTokens() || tokens != parent.getTokens()
                || tokens != throughParent.getTokens() || tokens != child.getTokens()) return 11;
        if (tokens == ordinary.getTokens() || tokens == second.getTokens()) return 12;
        String retained = new String("retained");
        tokens.add(retained);
        if (api.getTokens().size() != 1 || parent.getTokens().get(0) != retained
                || ordinary.getTokens().size() != 0 || second.getTokens().size() != 0) return 13;
        api.getTokens().add("second");
        if (tokens.size() != 2 || child.getTokens().size() != 2) return 14;
        if (parent.bump() != 1 || child.getCount() != 1 || api.value() != 101
                || throughParent.value() != 101 || parent.dispatch() != 101) return 15;
        if (child.bump() != 2 || parent.getCount() != 2 || parent.dispatch() != 102
                || ordinary.getCount() != 0 || second.getCount() != 0) return 16;

        ImplicitChild implicitOrdinary = new ImplicitChild();
        Object implicitObject = Class.forName("NativeReflectionCompletedParentProbe$ImplicitChild")
                .getConstructor().newInstance();
        Base implicitParent = (Base) implicitObject;
        API implicitAPI = (API) implicitParent;
        if (implicitObject.getClass() != ImplicitChild.class || implicitObject == implicitOrdinary
                || implicitObject != implicitParent || implicitObject != implicitAPI) return 17;
        if (implicitParent.getTokens() == implicitOrdinary.getTokens()
                || implicitAPI.getTokens() != implicitParent.getTokens()) return 18;
        implicitAPI.getTokens().add(retained);
        ImplicitChild implicitChild = (ImplicitChild) implicitObject;
        implicitParent.setBaseOptions(baseMarker);
        implicitChild.setChildOptions(childMarker);
        if (implicitChild.getBaseOptions() != baseMarker || implicitChild.getChildOptions() != childMarker
                || implicitOrdinary.getBaseOptions() != null || implicitOrdinary.getChildOptions() != null) return 19;
        if (implicitParent.bump() != 1 || implicitAPI.value() != 101
                || implicitParent.getTokens().get(0) != retained || implicitOrdinary.getTokens().size() != 0) return 20;
        Object absentObject = null;
        Base absentParent = (Base) absentObject;
        API absentAPI = (API) absentObject;
        API absentParentAPI = (API) absentParent;
        if (absentParent != null || absentAPI != null || absentParentAPI != null) return 21;

        castEvents = 0;
        Base checkedAbsent = (Base) checkedObject(child, 0);
        if (checkedAbsent != null || castEvents != 1) return 22;
        castEvents = 0;
        Base checkedPresent = (Base) checkedObject(child, 1);
        if (castEvents != 1 || checkedPresent != child || checkedPresent.getClass() != Child.class
                || checkedPresent.getCount() != 2 || checkedPresent.getTokens() != tokens) return 23;
        API checkedParentAPI = (API) checkedPresent;
        if (checkedParentAPI != child || checkedParentAPI.value() != 102) return 24;
        castEvents = 0;
        boolean sameCastFailure = false;
        try { Base ignored = (Base) checkedObject(child, 2); }
        catch (IllegalStateException failure) { sameCastFailure = failure == castFailure; }
        if (!sameCastFailure || castEvents != 1) return 25;

        castEvents = 0;
        API checkedAbsentAPI = (API) checkedObject(child, 0);
        if (checkedAbsentAPI != null || castEvents != 1) return 26;
        castEvents = 0;
        API checkedPresentAPI = (API) checkedObject(child, 1);
        if (castEvents != 1 || checkedPresentAPI != child || checkedPresentAPI.value() != 102
                || checkedPresentAPI.getTokens() != tokens) return 27;
        castEvents = 0;
        boolean sameAPIFailure = false;
        try { API ignored = (API) checkedObject(child, 2); }
        catch (IllegalStateException failure) { sameAPIFailure = failure == castFailure; }
        if (!sameAPIFailure || castEvents != 1) return 28;
        return 0;
    }

    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
