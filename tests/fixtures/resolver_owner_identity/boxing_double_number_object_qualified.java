package p; class Target { Target(java.lang.Number value) {} Target(java.lang.Object other) {} } class Probe { static Target make(double x) { return new Target(x); } }
