import java.util.Collection;
import java.util.List;
class MethodGeneric<E> { <U extends Number> MethodGeneric(Collection<? extends E> values,U number) {} }
public class GenericAdaptationNegative {
    private static void accept(Collection<String> values) {}
    @SuppressWarnings({"rawtypes","unchecked"})
    public static void raw(List values) { accept(values); }
    public static Object methodConstructor(List<String> values) { return new MethodGeneric<String>(values,Integer.valueOf(1)); }
}
