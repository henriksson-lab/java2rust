package catchprobe;

import java.util.List;

public class CloneBase implements Cloneable {
    public static int births;
    public Object shared;
    public List<Object> values;
    public int number;

    public CloneBase(Object shared, List<Object> values, int number) {
        births = births + 1;
        this.shared = shared;
        this.values = values;
        this.number = number;
    }

    public CloneBase copy() throws CloneNotSupportedException {
        return (CloneBase) super.clone();
    }
    public CloneBase copyValues() {
        try {
            CloneBase copy = (CloneBase) super.clone();
            copy.values = new java.util.ArrayList<>(values);
            return copy;
        } catch (CloneNotSupportedException myError) {
            throw new UnsupportedOperationException(myError.getMessage(), myError);
        }
    }
}
