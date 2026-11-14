package p;
class Target { static <T> int f(T x){return 1;} static int f(java.lang.Number x){return 2;} }
class Probe { static int make(java.lang.Integer x) { return Target.f(x); } }
