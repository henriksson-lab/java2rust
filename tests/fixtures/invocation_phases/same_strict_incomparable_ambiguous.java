package p;
class Target { Target(java.lang.CharSequence a,java.lang.Object b){} Target(java.lang.Object a,java.lang.CharSequence b){} }
class Probe { static Target make(java.lang.String a,java.lang.String b) { return new Target(a,b); } }
