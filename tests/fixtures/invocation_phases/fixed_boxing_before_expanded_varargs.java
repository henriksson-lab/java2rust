package p;
class Target { Target(java.lang.Object x){} Target(long... xs){} }
class Probe { static Target make(int x) { return new Target(x); } }
