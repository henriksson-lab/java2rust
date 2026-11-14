package p;
import java.util.List;
import java.util.Collection;
import java.util.Map;

class Target { Target(Collection<String> value) {} Target(int sentinel) {} }
class Probe { static Target make(Collection<String> x) { return new Target(x); } }
