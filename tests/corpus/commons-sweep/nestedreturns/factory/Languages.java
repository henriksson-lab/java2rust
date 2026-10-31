package factory;
import java.util.Set;
public class Languages {
    public static class LanguageSet {
        public final int size;
        LanguageSet(int size) { this.size = size; }
        public static LanguageSet from(Set<String> values) { return new LanguageSet(values.size()); }
    }
}
