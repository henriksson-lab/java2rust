package p;
class Target { Target(long x){} Target(java.lang.Integer x){} }
class Probe { static Target make(int x) { return new Target(x); } }
