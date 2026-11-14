package p;
import java.util.List;
import java.util.Collection;
import java.util.Map;
class String {}
class Target { Target(Collection<java.lang.String> value) {} Target(int sentinel) {} }
class Probe { static Target make(List<String> x) { return new Target(x); } }
