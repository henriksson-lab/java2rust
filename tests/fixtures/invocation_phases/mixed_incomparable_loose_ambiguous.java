package p;
class Target { Target(long a,java.lang.Integer b){} Target(java.lang.Integer a,long b){} }
class Probe { static Target make(int a,int b) { return new Target(a,b); } }
