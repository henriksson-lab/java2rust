package p;
class Target { static <T> int f(java.util.List<T> x){return 1;} static int f(java.util.Collection<java.lang.String> x){return 2;} }
class Probe { static int make(java.util.List<java.lang.String> x) { return Target.f(x); } }
