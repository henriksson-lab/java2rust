package p; class Target { Target(Byte value) {} Target(Object other) {} } class Probe { static Target make(int x) { return new Target(1); } }
