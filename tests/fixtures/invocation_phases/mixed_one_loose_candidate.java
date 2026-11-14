package p;
class Target { Target(long a,java.lang.Object b){} Target(java.lang.Integer a,java.lang.Integer b){} }
class Probe { static Target make(int a,java.lang.Integer b) { return new Target(a,b); } }
