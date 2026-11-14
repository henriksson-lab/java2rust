package p; class Target { Target(java.lang.Long value) {} Target(java.lang.Object other) {} } class Probe { static Target make(int x) { return new Target(x); } }
