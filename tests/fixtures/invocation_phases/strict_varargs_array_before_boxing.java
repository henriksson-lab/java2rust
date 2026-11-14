package p;
class Target { Target(long a,java.lang.Object... rest){} Target(java.lang.Integer a,java.lang.Object rest){} }
class Probe { static Target make(int a,java.lang.Object[] rest) { return new Target(a,rest); } }
