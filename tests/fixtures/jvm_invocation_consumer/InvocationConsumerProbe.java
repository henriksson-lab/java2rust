import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
@SuppressWarnings({"unchecked","rawtypes"})
public class InvocationConsumerProbe {
    public int marks;
    public String left;
    public String right;
    public RuntimeException failure;
    private String first() { marks = marks * 10 + 1; if (failure != null) { throw failure; } return left; }
    private String second() { marks = marks * 10 + 2; return right; }
    public String format() { return String.format("%s|%s",first(),second()); }
    public String repeated() { return String.format("%s/%s",first(),first()); }
    public String twins() { String a = String.format("%s",first()); String b = String.format("%s",second()); return String.format("%s:%s",a,b); }
    public static <T> T id(Object value) { return (T)value; }
    public String erasedTail(Object value) { return String.format("%s",InvocationConsumerProbe.<String>id(value)); }
    public String assigned(Object value) { String text = InvocationConsumerProbe.<String>id(value); return text; }
    public String explicit(Object value) { return String.format("%s",(String)InvocationConsumerProbe.<String>id(value)); }
    public List<?> consume(List<?> values) { return values; }
    public Collection<?> collection(Collection<?> values) { return values; }
    public List<?> rawList(List values) { return consume(values); }
    public Collection<?> rawArrayList(ArrayList values) { return collection(values); }
    public boolean negated(String receiver,String argument) { return !receiver.equals(argument); }
    public boolean negatedOrdered() { return !first().equals(second()); }
    public boolean negatedLazy(boolean skip) { return skip || !first().equals(second()); }
}
