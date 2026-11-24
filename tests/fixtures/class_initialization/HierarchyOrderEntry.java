class InitializationOrderCounter {
    static int events;
    static int note(int event) { events = events * 10 + event; return event; }
}
interface InitializationRoot {
    int ROOT = InitializationOrderCounter.note(1);
    default int root() { return 1; }
}
interface InitializationPlain extends InitializationRoot {
    int PLAIN = InitializationOrderCounter.note(9);
}
interface InitializationLeft extends InitializationPlain {
    int LEFT = InitializationOrderCounter.note(2);
    default int left() { return 2; }
}
interface InitializationRight extends InitializationRoot {
    int RIGHT = InitializationOrderCounter.note(3);
    default int right() { return 3; }
}
class InitializationParent {
    static int parent = InitializationOrderCounter.note(4);
}
class InitializationChild extends InitializationParent implements InitializationLeft, InitializationRight {
    static int child = InitializationOrderCounter.note(5);
    static int touch() { return InitializationOrderCounter.events; }
}
public class HierarchyOrderEntry {
    public static int run() { return InitializationChild.touch(); }
    public static void main(String[] args) { System.out.println(run() == 41235 ? 0 : 1); }
}
