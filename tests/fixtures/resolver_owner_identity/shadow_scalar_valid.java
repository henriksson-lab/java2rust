package p;
import java.util.List;
import java.util.Collection;
import java.util.Map;
class String {}
class Target { Target(String value) {} Target(java.lang.CharSequence nativeValue) {} }
class Probe { static Target make(String x) { return new Target(x); } }
