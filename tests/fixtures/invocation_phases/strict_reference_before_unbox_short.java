package p;
class Target { Target(long x){} Target(Object x){} }
class Probe { static Target make(Integer x) { return new Target(x); } }
