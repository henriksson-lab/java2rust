package p;
class Target { static <T> int f(T x){return 1;} static int f(long x){return 2;} }
class Probe { static int make(int x) { return Target.f(x); } }
