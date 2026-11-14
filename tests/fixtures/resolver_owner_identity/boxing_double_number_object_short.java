package p; class Target { Target(Number value) {} Target(Object other) {} } class Probe { static Target make(double x) { return new Target(x); } }
