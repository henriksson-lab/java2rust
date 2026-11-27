import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
public class GenericAdaptationProbe {
    public int marks;
    public List<String> strings(Collection<String> values) { return new ArrayList<String>(values); }
    public List<SourceItem> items(Collection<SourceItem> values) { return new ArrayList<SourceItem>(values); }
    public Set<SourceItem> unique(Collection<SourceItem> values) { return new HashSet<SourceItem>(values); }
    public List<?> capture(List<?> values) { return new ArrayList<>(values); }
    public int append(List<String> target,List<String> source) { target.addAll(source); return target.size(); }
    public Collection<SourceItem> view(List<SourceItem> values) { return Collections.unmodifiableCollection(values); }
    public GenericSink sink(List<String> values) { return new GenericSink(values); }
    public String first(List<String> values) { return values.get(0); }
    public String sinkFirst(GenericSink sink) { return sink.values().iterator().next(); }
    private Map<Class<?>,GenericFace<?,? extends Throwable>> acceptMap(Map<Class<?>,GenericFace<?,? extends Throwable>> values) { return values; }
    public Map<Class<?>,GenericFace<?,? extends Throwable>> nested() { return acceptMap(new HashMap<>()); }
    public Map<Class<?>,GenericFace<?,? extends Throwable>> forward(HashMap<Class<?>,GenericFace<?,? extends Throwable>> values) { return acceptMap(values); }
    private int mark() { marks = marks + 1; return marks; }
    private int finish(Object first,int second) { return second; }
    public int ordered(Collection<String> values) { return finish(new ArrayList<String>(values),mark()); }
    private List<String> recv(List<String> values) { marks = marks * 10 + 1; return values; }
    private List<String> arg(List<String> values) { marks = marks * 10 + 2; return values; }
    public int discardOrdered(List<String> target,List<String> source) { recv(target).addAll(arg(source)); return marks; }
    public boolean changed(List<String> target,List<String> source) { return target.addAll(source); }
}
