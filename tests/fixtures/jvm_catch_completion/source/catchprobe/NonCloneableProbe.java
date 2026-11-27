package catchprobe;

public class NonCloneableProbe {
    public Throwable caught;

    public Object copy() {
        try {
            return super.clone();
        } catch (CloneNotSupportedException failure) {
            caught = failure;
            throw new UnsupportedOperationException(failure);
        }
    }
}
