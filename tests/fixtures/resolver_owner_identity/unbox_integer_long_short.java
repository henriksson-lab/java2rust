package p; class Target { Target(long value) {} Target(boolean other) {} } class Probe { static Target make(Integer x) { return new Target(x); } }
