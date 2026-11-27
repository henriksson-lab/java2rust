package functionalprobe;

import java.util.function.Consumer;

public class SourceConsumerFactory {
    public static final Consumer<SourceState> CONSUMER = state -> state.touch();

    static {
        SourceState.factories = SourceState.factories + 1;
    }

    public static Consumer<SourceState> get() {
        return CONSUMER;
    }
}
