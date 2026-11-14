package p;
import java.util.List;
import java.util.Collection;
import java.util.Map;

class Target { Target(Map<java.lang.String,java.lang.String> value) {} Target(int sentinel) {} }
class Probe { static Target make(Map<String,String> x) { return new Target(x); } }
