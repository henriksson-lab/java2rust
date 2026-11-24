class AssignmentEvents {
    static int events;
    static int note(int value) { events = events * 10 + value; return value; }
    static int argument() { note(2); return 8; }
}
class InitializedAssignmentCell {
    static int ready = AssignmentEvents.note(1);
    int value;
    InitializedAssignmentCell(int value) { this.value = value; AssignmentEvents.note(3); }
}
public class CompletedAssignmentEntry {
    static InitializedAssignmentCell retained;
    static InitializedAssignmentCell make() {
        InitializedAssignmentCell value;
        try { value = new InitializedAssignmentCell(AssignmentEvents.argument()); retained = value; }
        finally { AssignmentEvents.note(4); }
        return value;
    }
    public static int run() {
        InitializedAssignmentCell value = make();
        if (value != retained || value.value != 8) return 1;
        if (AssignmentEvents.events != 1234) return 2;
        value.value = 19;
        return retained.value == 19 ? 0 : 3;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
