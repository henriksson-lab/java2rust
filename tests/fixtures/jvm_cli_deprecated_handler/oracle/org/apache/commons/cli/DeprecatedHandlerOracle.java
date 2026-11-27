package org.apache.commons.cli;

import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.util.function.Consumer;

public final class DeprecatedHandlerOracle {
    private static String hex(String value) {
        StringBuilder result = new StringBuilder();
        for (char unit : value.toCharArray()) result.append(String.format("%04x", (int) unit));
        return result.toString();
    }
    private static String observe(Consumer<Option> handler, Object value) throws Exception {
        PrintStream saved = System.out;
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        PrintStream replacement = new PrintStream(bytes, true, "UTF-8");
        String outcome = "ok";
        System.setOut(replacement);
        try {
            @SuppressWarnings("unchecked") Consumer<Object> raw = (Consumer<Object>) (Consumer<?>) handler;
            raw.accept(value);
        } catch (RuntimeException error) {
            outcome = error.getClass().getName();
        } finally {
            replacement.flush();
            System.setOut(saved);
        }
        return outcome + ":" + hex(bytes.toString(StandardCharsets.UTF_8));
    }
    public static void main(String[] args) throws Exception {
        Consumer<Option> handler = CommandLine.Builder.DEPRECATED_HANDLER;
        System.out.println("handler=" + (handler == CommandLine.Builder.DEPRECATED_HANDLER));
        Option.Builder builder = Option.builder("p");
        Option plain = builder.build();
        System.out.println("plain=" + observe(handler, plain));
        builder.deprecated();
        Option deprecated = builder.build();
        System.out.println("deprecated=" + observe(handler, deprecated));
        builder.deprecated((DeprecatedAttributes) null);
        Option reset = builder.build();
        System.out.println("reset=" + observe(handler, reset));
        System.out.println("snapshot=" + observe(handler, deprecated));
        System.out.println("null=" + observe(handler, null));
        System.out.println("wrong=" + observe(handler, "wrong"));
    }
}
