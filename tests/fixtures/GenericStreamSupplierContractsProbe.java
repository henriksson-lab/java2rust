import java.util.List;
import java.util.Optional;
import java.util.function.Supplier;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public class GenericStreamSupplierContractsProbe {
    static class Value {
        final int id;
        Value(int id) { this.id = id; }
    }
    interface Factory<T> {
        T next();
        default Stream<T> stream() { return Stream.generate(this::next).sequential(); }
    }
    static class Alternating implements Factory<Value> {
        final Value value;
        int calls;
        Alternating(Value value) { this.value = value; }
        public Value next() { return ++calls % 2 == 0 ? null : value; }
    }
    static class Fixed implements Factory<Value> {
        final Value value;
        Fixed(Value value) { this.value = value; }
        public Value next() { return value; }
    }
    static Factory<Value> choose(boolean fixed, Value value) {
        return fixed ? new Fixed(value) : new Alternating(value);
    }
    interface Base { int touch(); }
    interface Child extends Base { }
    static class Counter implements Child {
        int calls;
        public int touch() { return ++calls; }
    }
    public static int run() {
        Value value = new Value(7);
        Factory<Value> factory = choose(false, value);
        List<Value> first = factory.stream().limit(3).collect(Collectors.toList());
        if (first.size() != 3 || first.get(0) != value || first.get(1) != null || first.get(2) != value) return 1;
        Factory<Value> fixed = choose(true, value);
        if (fixed.stream().limit(1).collect(Collectors.toList()).get(0) != value) return 2;
        int[] terminal = {0, 0};
        factory.stream().limit(3).forEach(item -> {
            if (item == null) ++terminal[0];
            else terminal[1] += item.id;
        });
        if (terminal[0] != 2 || terminal[1] != 7) return 3;

        Counter counter = new Counter();
        Child child = counter;
        int[] draws = {0};
        Supplier<Child> supplier = () -> ++draws[0] == 2 ? null : child;
        Stream<Base> widened = Stream.<Base>generate(supplier).limit(3);
        Stream<Base> expected = Stream.generate(supplier);
        if (draws[0] != 0) return 4;
        supplier = null;
        List<Base> bases = widened.collect(Collectors.toList());
        if (draws[0] != 3 || bases.get(0) != child || bases.get(1) != null || bases.get(2) != child) return 5;
        if (bases.get(0).touch() != 1 || child.touch() != 2 || counter.calls != 2) return 6;
        if (expected.limit(1).collect(Collectors.toList()).get(0) != child || draws[0] != 4) return 7;

        int[] optionDraws = {0};
        Supplier<Optional<Value>> options = () -> ++optionDraws[0] == 1 ? null : Optional.empty();
        List<Optional<Value>> optionalValues = Stream.generate(options).limit(2).collect(Collectors.toList());
        if (optionDraws[0] != 2 || optionalValues.get(0) != null) return 8;
        if (optionalValues.get(1) == null || optionalValues.get(1).isPresent()) return 9;

        Supplier<Value> leaf = () -> value;
        Supplier<Supplier<Value>> outer = () -> leaf;
        Stream<Supplier<Value>> nested = Stream.generate(outer).limit(1);
        outer = null;
        Supplier<Value> returned = nested.collect(Collectors.toList()).get(0);
        if (returned != leaf || returned.get() != value) return 10;
        if (counter.calls != 2 || draws[0] != 4) return 11;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
