import java.util.Collection;
public class GenericSink {
    private final Collection<String> values;
    public GenericSink(Collection<String> values) { this.values = values; }
    public Collection<String> values() { return values; }
}
