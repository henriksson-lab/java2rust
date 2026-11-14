package p;
class Target { static int f(long x){return 1;} static int f(java.lang.Object x){return 2;} }
class Probe { static int make(java.lang.Integer x) { return Target.f(x); } }
