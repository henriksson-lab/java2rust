package p;
class Target { Target(long x){} Target(Integer x){} }
class Probe { static Target make(int x) { return new Target(x); } }
