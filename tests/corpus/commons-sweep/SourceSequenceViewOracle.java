import java.util.regex.Pattern;
public class SourceSequenceViewOracle {
    static <T> void exercise(SourceSequenceViewProbe.Sequence<T> owner) {
        CharSequence view = owner;
        System.out.println(view.length());
        var callback = SourceSequenceViewProbe.escaped(owner);
        System.out.println(callback.get() == owner);
        var matcher = Pattern.compile(".").matcher(view);
        System.out.println(matcher.matches());
        System.out.println(matcher.group().length());
        CharSequence slice = view.subSequence(0, 2);
        System.out.println(slice == owner);
        System.out.println((int) slice.charAt(1));
        System.out.println(owner.reads());
        System.out.println(owner.slices());
        owner.mode(1);
        System.out.println(view.subSequence(0, 2) == null);
        System.out.println(callback.get() == null);
        owner.mode(2);
        try { view.subSequence(0, 2); }
        catch (IllegalStateException error) { System.out.println(error.getClass().getSimpleName() + ":" + error.getMessage()); }
        try { callback.get(); }
        catch (IllegalStateException error) { System.out.println(error.getClass().getSimpleName() + ":" + error.getMessage()); }
        System.out.println(owner.slices());
        owner.mode(0);
        matcher = null;
        owner = null;
        view = null;
        System.out.println(callback.get() == slice);
        callback = null;
        System.out.println((int) slice.charAt(0));
    }
    public static void main(String[] args) {
        exercise(new SourceSequenceViewProbe.Sequence<Object>(new Object(), "\uD83D\uDE00"));
        exercise(SourceSequenceViewProbe.shared());
    }
}
