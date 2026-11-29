package org.apache.commons.cli;

import java.util.function.Consumer;
import java.util.Comparator;

public class Option {
    public int value;
    public Option(int value) { this.value = value; }

    public static class Builder {
        private Consumer<Option> handler;
        private Comparator<Option> comparator;
        public Builder handler(Consumer<Option> value) { handler = value; return this; }
        public Builder comparator(Comparator<Option> value) { comparator = value; return this; }
        public Consumer<Option> handler() { return handler; }
        public Comparator<Option> comparator() { return comparator; }
    }
}
