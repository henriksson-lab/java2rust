package p;
import java.util.List;
import java.util.Collection;
import java.util.Map;

class Target { Target(Collection<String> value) {} Target(int sentinel) {} }
class Probe { static Target make(java.util.List<String> x) { return new Target(x); } }
