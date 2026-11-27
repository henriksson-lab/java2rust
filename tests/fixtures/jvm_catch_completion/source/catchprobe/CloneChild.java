package catchprobe;

import java.util.List;

public class CloneChild extends CloneBase {
    public int child;

    public CloneChild(Object shared, List<Object> values, int number, int child) {
        super(shared, values, number);
        this.child = child;
    }
}
