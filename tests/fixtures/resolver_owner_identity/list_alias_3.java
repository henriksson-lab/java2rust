package p;
import java.util.List;
import java.util.Collection;
import java.util.Map;

class Target { Target(List<java.lang.String> value) {} Target(int sentinel) {} }
class Probe { static Target make(List<java.lang.String> x) { return new Target(x); } }
