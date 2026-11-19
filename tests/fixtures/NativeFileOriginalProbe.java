import java.io.File;
import java.io.Serializable;

public class NativeFileOriginalProbe {
    interface Converter<T, E extends Throwable> {
        T apply(String value) throws E;
    }

    static int inputs;

    static String input(boolean absent) {
        inputs++;
        return absent ? null : "sam/path";
    }

    static Converter<File, NullPointerException> converter() {
        return File::new;
    }

    static File retain(File value) {
        return value;
    }

    static int checkedCalls;

    static String checkedPath(boolean fail) throws Exception {
        checkedCalls++;
        if (fail) throw new Exception("string source");
        return "checked/path";
    }

    static File checkedFile(boolean fail) throws Exception {
        checkedCalls++;
        if (fail) throw new Exception("file receiver");
        return new File("receiver/path");
    }

    static File castText(String value) {
        return (File) (Object) value;
    }

    public static int run() {
        // These facts must exist before the first native File birth.
        if (!File.class.getName().equals("java.io.File")) return 1;
        if (File.class.isInterface() || File.class.isEnum()) return 2;
        if (!Object.class.isAssignableFrom(File.class)) return 3;
        if (!Serializable.class.isAssignableFrom(File.class)) return 4;
        if (!Comparable.class.isAssignableFrom(File.class)) return 5;

        String original = "alpha/../beta";
        File file = new File(original);
        File alias = retain(file);
        Object erased = alias;
        if (file != alias || erased != file || (File) erased != file) return 6;
        if (file.getPath() != original || file.toString() != original) return 7;
        if (erased.toString() != original || erased.getClass() != File.class) return 8;
        if (file.isAbsolute() || !file.getPath().equals("alpha/../beta")) return 9;

        File equal = new File("alpha/../beta");
        if (file == equal || !file.equals(equal) || !erased.equals(equal)) return 10;
        if (file.hashCode() != (original.hashCode() ^ 1234321)) return 11;
        if (erased.hashCode() != file.hashCode() || equal.hashCode() != file.hashCode()) return 12;
        if (file.equals(null) || file.equals("alpha/../beta")) return 13;
        if ((File) (Object) null != null || retain(null) != null) return 14;
        boolean wrongCast = false;
        try {
            File ignored = (File) (Object) "not a file";
        } catch (ClassCastException expected) {
            wrongCast = true;
        }
        if (!wrongCast) return 15;

        String unnormalized = "alpha//beta///";
        File normalized = new File(unnormalized);
        if (!normalized.getPath().equals("alpha/beta")) return 16;
        if (normalized.getPath() == unnormalized) return 17;
        if (normalized.getPath() != normalized.toString()) return 18;
        if (!normalized.equals(new File("alpha/beta"))) return 19;
        if (normalized.hashCode() != ("alpha/beta".hashCode() ^ 1234321)) return 20;
        File slashes = new File("////");
        if (!slashes.getPath().equals("/") || !slashes.isAbsolute()) return 21;

        String unusual = new String(new char[] {'x', (char) 0xD800, (char) 0, 'y'});
        File units = new File(unusual);
        Object unitsErased = units;
        if (units.getPath() != unusual || units.toString() != unusual || unitsErased.toString() != unusual) return 22;
        if (units.getPath().length() != 4 || units.getPath().charAt(1) != (char) 0xD800 || units.getPath().charAt(2) != 0) return 23;
        if (units.hashCode() != (unusual.hashCode() ^ 1234321)) return 24;

        inputs = 0;
        Converter<File, NullPointerException> factory = converter();
        if (inputs != 0) return 25;
        File fromReference = factory.apply(input(false));
        if (inputs != 1 || !fromReference.getPath().equals("sam/path")) return 26;
        Object escaped = fromReference;
        if ((File) escaped != fromReference || escaped.getClass() != File.class) return 27;
        boolean referenceNull = false;
        try {
            factory.apply(input(true));
        } catch (NullPointerException expected) {
            referenceNull = true;
        }
        if (!referenceNull || inputs != 2) return 28;
        boolean directNull = false;
        try {
            new File(input(true));
        } catch (NullPointerException expected) {
            directNull = true;
        }
        if (!directNull || inputs != 3) return 29;

        String cwd = System.getProperty("user.dir");
        String absoluteExpected = cwd.endsWith("/") ? cwd + original : cwd + "/" + original;
        if (!file.getAbsolutePath().equals(absoluteExpected)) return 30;
        File absolute = file.getAbsoluteFile();
        File secondAbsolute = file.getAbsoluteFile();
        if (absolute == file || secondAbsolute == absolute || !absolute.equals(secondAbsolute)) return 31;
        if (!absolute.getPath().equals(absoluteExpected) || !absolute.isAbsolute()) return 32;
        File alreadyAbsolute = new File("/native-file-original-probe");
        File freshAbsolute = alreadyAbsolute.getAbsoluteFile();
        if (freshAbsolute == alreadyAbsolute || !freshAbsolute.equals(alreadyAbsolute)) return 33;
        if (freshAbsolute.getPath() != alreadyAbsolute.getPath()) return 34;
        if (!new File("").getAbsolutePath().equals(cwd)) return 35;

        checkedCalls = 0;
        boolean selected = inputs == 3;
        try {
            File directChecked = new File(checkedPath(false));
            if (!directChecked.getPath().equals("checked/path") || checkedCalls != 1) return 36;
            File conditionalChecked = new File(selected ? checkedPath(false) : checkedPath(true));
            if (!conditionalChecked.getPath().equals("checked/path") || checkedCalls != 2) return 37;
            String directReceiver = checkedFile(false).getPath();
            if (!directReceiver.equals("receiver/path") || checkedCalls != 3) return 38;
            String conditionalReceiver = (selected ? checkedFile(false) : checkedFile(true)).getPath();
            if (!conditionalReceiver.equals("receiver/path") || checkedCalls != 4) return 39;
        } catch (Exception unexpected) {
            return 40;
        }
        boolean stringFailure = false;
        try {
            new File(selected ? checkedPath(true) : checkedPath(false));
        } catch (Exception expected) {
            stringFailure = expected.getMessage().equals("string source");
        }
        if (!stringFailure || checkedCalls != 5) return 41;
        boolean receiverFailure = false;
        try {
            (selected ? checkedFile(true) : checkedFile(false)).getPath();
        } catch (Exception expected) {
            receiverFailure = expected.getMessage().equals("file receiver");
        }
        if (!receiverFailure || checkedCalls != 6) return 42;

        if (file.getClass() != File.class) return 43;
        try {
            if (checkedFile(false).getClass() != File.class || checkedCalls != 7) return 44;
        } catch (Exception unexpected) {
            return 45;
        }
        boolean nullClass = false;
        try {
            File retainedNull = retain(null);
            retainedNull.getClass();
        } catch (NullPointerException expected) {
            nullClass = true;
        }
        if (!nullClass) return 46;
        boolean classReceiverFailure = false;
        try {
            checkedFile(true).getClass();
        } catch (Exception expected) {
            classReceiverFailure = expected.getMessage().equals("file receiver");
        }
        if (!classReceiverFailure || checkedCalls != 8) return 47;
        if (castText(null) != null) return 48;
        boolean textClassCast = false;
        try {
            castText("not a File");
        } catch (ClassCastException expected) {
            textClassCast = true;
        }
        if (!textClassCast) return 49;
        return 0;
    }

    public static void main(String[] args) {
        System.out.println(run());
    }
}
