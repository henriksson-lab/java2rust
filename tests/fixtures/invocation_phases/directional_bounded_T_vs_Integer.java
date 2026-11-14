package p;
class Target { static <T extends java.lang.Number> int f(T x){return 1;} static int f(java.lang.Integer x){return 2;} }
class Probe { static int make(java.lang.Integer x) { return Target.f(x); } }
