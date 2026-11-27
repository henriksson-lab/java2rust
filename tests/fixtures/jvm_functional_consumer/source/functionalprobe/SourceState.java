package functionalprobe;

public class SourceState {
    public static int factories;
    public int calls;
    public int value;
    public RuntimeException failure;

    public SourceState(int value) {
        this.value = value;
    }

    public void touch() {
        calls = calls + 1;
        if (failure != null) {
            throw failure;
        }
        value = value + 1;
    }
}
