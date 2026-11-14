package p;
class Target { Target(long x){} Target(java.lang.Object x){} }
class Probe { static Target make(java.lang.Integer x) { return new Target(x); } }
