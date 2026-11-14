package p;
import java.util.List;
import java.util.Collection;
import java.util.Map;
class String {}
class Target { Target(List<String> value) {} Target(Collection<java.lang.String> nativeValue) {} }
class Probe { static Target make(List<String> x) { return new Target(x); } }
