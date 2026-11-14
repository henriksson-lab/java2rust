package p; class Target { Target(java.lang.Byte value) {} Target(java.lang.Object other) {} } class Probe { static Target make(int x) { return new Target(1); } }
