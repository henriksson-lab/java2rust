package functionalprobe;

import java.util.function.Consumer;

public class FunctionalConsumerOracle {
    @SuppressWarnings({"rawtypes", "unchecked"})
    public static void main(String[] args) {
        System.out.println("before=" + SourceState.factories);
        Consumer<SourceState> consumer = SourceConsumerFactory.get();
        System.out.println("factory=" + SourceState.factories + ":" + (consumer == SourceConsumerFactory.get()));
        SourceState first = new SourceState(10);
        SourceState second = new SourceState(100);
        consumer.accept(first);
        System.out.println("first=" + first.calls + ":" + first.value);
        first.value = 30;
        consumer.accept(first);
        System.out.println("mutated=" + first.calls + ":" + first.value);
        consumer.accept(second);
        System.out.println("second=" + second.calls + ":" + second.value + ":" + (first != second));
        try {
            consumer.accept(null);
            throw new AssertionError("expected null receiver");
        } catch (NullPointerException error) {
            System.out.println("null=" + error.getClass().getName() + ":" + first.calls);
        }
        try {
            ((Consumer) consumer).accept(new Object());
            throw new AssertionError("expected generic SAM checkcast");
        } catch (ClassCastException error) {
            System.out.println("wrong=" + error.getClass().getName() + ":" + first.calls + ":" + second.calls);
        }
        RuntimeException failure = new IllegalStateException("retained");
        first.failure = failure;
        try {
            consumer.accept(first);
            throw new AssertionError("expected retained failure");
        } catch (RuntimeException error) {
            System.out.println("throw=" + (error == failure) + ":" + first.calls + ":" + first.value);
        }
        first.failure = null;
        consumer.accept(first);
        System.out.println("recovered=" + first.calls + ":" + first.value);
        consumer.accept(second);
        System.out.println("independent=" + second.calls + ":" + second.value + ":" + first.calls + ":" + first.value + ":" + SourceState.factories);
    }
}
