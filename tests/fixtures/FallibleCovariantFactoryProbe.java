
interface Product<T> {
    T value();
}

interface Factory<P> {
    P create() throws Exception;
}

class TextProduct implements Product<String> {
    public String value() { return "text"; }
}

class TextFactory implements Factory<TextProduct> {
    public TextProduct create() throws Exception {
        return new TextProduct();
    }
}

class FactorySource {
    Factory<? extends Product<String>> factory() {
        return new TextFactory();
    }
}

class ThrowingTextFactory implements Factory<TextProduct> {
    static int calls;
    public TextProduct create() throws Exception {
        calls++;
        throw new Exception("create failed");
    }
}

class ThrowingFactorySource {
    Factory<? extends Product<String>> factory() {
        return new ThrowingTextFactory();
    }
}

public class FallibleCovariantFactoryProbe {
    static int run() throws Exception {
        Factory<? extends Product<String>> successful = new FactorySource().factory();
        Product<String> product = successful.create();
        if (!"text".equals(product.value())) return 1;
        Factory<? extends Product<String>> failing = new ThrowingFactorySource().factory();
        try {
            failing.create();
            return 2;
        } catch (Exception failure) {
            if (!"create failed".equals(failure.getMessage())) return 3;
        }
        if (ThrowingTextFactory.calls != 1) return 4;
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
