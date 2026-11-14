package p;
class Target { static int f(java.lang.String... xs){return 1;} static int f(java.lang.Object... xs){return 2;} }
class Probe { static int make() { return Target.f(); } }
