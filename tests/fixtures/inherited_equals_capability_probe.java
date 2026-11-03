public class InheritedEqualsCapabilityProbe {
    static class Base {
        int mode;
        int calls;
        int touches;
        Base(int mode) { this.mode=mode; }
        int bump() { return ++touches; }
        public boolean equals(Object other) {
            calls++;
            bump();
            if(mode==1)throw new IllegalStateException("inherited");
            return other!=null && this==other;
        }
    }
    static class Child extends Base {
        Child(int mode) { super(mode); }
        int bump() { return super.bump()+1; }
    }
    static Child create(int mode) { return new Child(mode); }
    static Object expose(Child value) { return value; }
    public static void main(String[] args) {
        Child value=create(0);
        if(!value.equals(value)||value.equals(null))throw new AssertionError();
        if(value.calls!=2||value.touches!=2)throw new AssertionError();
        value.mode=1;
        try {value.equals(value);throw new AssertionError();}catch(IllegalStateException expected){}
        if(value.calls!=3||value.touches!=3)throw new AssertionError();
    }
}
