package p; class Target { Target(Integer value) {} Target(boolean other) {} } class Probe { static Target make(byte x) { return new Target(x); } }
