package p;
import java.util.List;
import java.util.Collection;
import java.util.Map;

class Target { Target(java.util.Collection<java.lang.String> value) {} Target(int sentinel) {} }
class Probe { static Target make(java.util.List<java.lang.String> x) { return new Target(x); } }
