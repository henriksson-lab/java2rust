import java.io.Serializable;
import java.util.ArrayList;
import java.util.List;

public class ResultUseProbe {
    private final List<String> strings = new ArrayList<>();
    private final List<SourcePayload> nodes = new ArrayList<>();
    public List rawStrings() { return strings; }
    public List rawNodes() { return nodes; }
    public Object wide() { return strings.get(0); }
    public Serializable serial() { return strings.get(0); }
    public boolean serialSame(Object expected) { Serializable value = strings.get(0); return value == expected; }
    public String narrow() { return strings.get(0); }
    public boolean same(Object expected) { return strings.get(0) == expected; }
    public Class<?> actualClass() { return strings.get(0).getClass(); }
    public int length() { return strings.get(0).length(); }
    public String[] array(String[] seed) { return strings.toArray(seed); }
    public SourcePayload node() { return nodes.get(0); }
    public Class<?> nodeClass() { return nodes.get(0).getClass(); }
    public SourcePayload[] nodeArray(SourcePayload[] seed) { return nodes.toArray(seed); }
    public void store(String[] array) { array[0] = strings.get(0); }
}
