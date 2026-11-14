package p;
class Target { Target(long a,long b){} Target(java.lang.Integer a,java.lang.Integer b){} }
class Probe { static Target make(int a,int b) { return new Target(a,b); } }
