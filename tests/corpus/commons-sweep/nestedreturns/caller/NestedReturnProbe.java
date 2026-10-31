package caller;
import java.util.HashSet;
import java.util.Arrays;
import factory.Languages;
import factory.Languages.LanguageSet;
public class NestedReturnProbe {
    static int selected(LanguageSet value) { return value.size; }
    static int selected(String value) { return -1; }
    public static int run() {
        if (selected(LanguageSet.from(new HashSet<>(Arrays.asList("x")))) != 1) return 1;
        if (selected(Languages.LanguageSet.from(new HashSet<>(Arrays.asList("x", "y")))) != 2) return 2;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
