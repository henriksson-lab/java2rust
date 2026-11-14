package p; class Target { Target(Integer value) {} Target(Object other) {} } class Probe { static Target make(int x) { return new Target(x); } }
