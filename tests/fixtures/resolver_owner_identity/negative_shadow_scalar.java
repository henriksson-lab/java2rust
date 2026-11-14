package p;
import java.util.List;
import java.util.Collection;
import java.util.Map;
class String {}
class Target { Target(java.lang.CharSequence value) {} Target(int sentinel) {} }
class Probe { static Target make(String x) { return new Target(x); } }
