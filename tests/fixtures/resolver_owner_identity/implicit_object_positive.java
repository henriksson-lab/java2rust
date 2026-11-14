package p; class Ordinary {} class Target { Target(java.lang.Object x) {} Target(int x) {} } class Probe { static Target make(Ordinary x) { return new Target(x); } }
