package refprobe;
public interface Loader {
    Class<?> apply(String name) throws ClassNotFoundException;
}
