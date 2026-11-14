package p;
class Target { Target(java.lang.String... xs){} Target(java.lang.Object... xs){} }
class Probe { static Target make() { return new Target(); } }
