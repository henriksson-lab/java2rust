package p; class Target { Target(java.lang.Integer value) {} Target(boolean other) {} } class Probe { static Target make(byte x) { return new Target(x); } }
