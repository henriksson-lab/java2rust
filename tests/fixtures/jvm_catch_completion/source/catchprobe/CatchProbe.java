package catchprobe;

public class CatchProbe {
    public int marks;
    public RuntimeException failure;
    public RuntimeException secondary;

    public int flow(int mode) {
        int result = 1;
        try {
            if (mode == 1) return 11;
            if (mode == 2) throw failure;
            result = 2;
        } catch (IllegalArgumentException caught) {
            result = 3;
        } catch (RuntimeException caught) {
            result = 4;
        }
        marks = marks + 1;
        return result + 10;
    }

    public int multi() {
        try {
            throw failure;
        } catch (IllegalArgumentException | IllegalStateException caught) {
            return 21;
        } catch (RuntimeException caught) {
            return 22;
        }
    }

    public int nested(int mode) {
        try {
            try {
                if (mode == 1) throw failure;
                return 31;
            } catch (IllegalArgumentException caught) {
                return 32;
            }
        } catch (RuntimeException caught) {
            return 33;
        }
    }

    public void rethrow() {
        try {
            throw failure;
        } catch (RuntimeException myError) {
            throw myError;
        }
    }

    public void wrap() {
        try {
            throw failure;
        } catch (RuntimeException type) {
            throw new UnsupportedOperationException(type);
        }
    }

    public void catchThrows() {
        try {
            throw failure;
        } catch (IllegalArgumentException caught) {
            throw secondary;
        } catch (RuntimeException caught) {
            marks = 99;
        }
    }

    public int classify(Throwable problem) throws Throwable {
        try {
            throw problem;
        } catch (Exception caught) {
            return 41;
        }
    }

    public int nullCase() {
        try {
            throw failure;
        } catch (NullPointerException caught) {
            return 51;
        }
    }

    public int slotCollision() {
        int self__ = 7;
        try {
            throw failure;
        } catch (RuntimeException self) {
            return self__;
        }
    }

    public int uninitialized(int mode) {
        int result;
        try {
            if (mode == 0) throw failure;
            result = 17;
        } catch (RuntimeException myError) {
            result = 23;
        }
        return result;
    }

    private String input(String text) {
        marks = marks + 1;
        return text;
    }

    public void discardDouble(String text) {
        Double.parseDouble(input(text));
    }
}
