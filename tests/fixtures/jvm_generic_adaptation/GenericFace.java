public interface GenericFace<T,E extends Throwable> { T apply(String value) throws E; }
