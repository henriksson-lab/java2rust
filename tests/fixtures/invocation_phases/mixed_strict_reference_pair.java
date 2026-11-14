package p;
class Target { Target(java.lang.Object a,java.lang.Object b){} Target(long a,long b){} }
class Probe { static Target make(java.lang.Integer a,java.lang.Integer b) { return new Target(a,b); } }
