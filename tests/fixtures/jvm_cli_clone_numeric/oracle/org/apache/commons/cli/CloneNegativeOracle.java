package org.apache.commons.cli;

import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Field;
import java.util.List;

public final class CloneNegativeOracle {
    @SuppressWarnings({"unchecked", "rawtypes"})
    public static void main(String[] args) throws Exception {
        Option source = Option.builder("copy").deprecated().type(Integer.class).build();
        String retained = new String("retained");
        List<String> original = source.getValuesList();
        original.add(retained);
        Field converter = Option.class.getDeclaredField("converter");
        converter.setAccessible(true);
        if (converter.get(source) != null) throw new AssertionError("expected null converter data");
        Option copy = (Option) source.clone();
        List<String> copied = copy.getValuesList();
        System.out.println("clone=" + (source != copy) + ":" + (source.getClass() == copy.getClass()) + ":" + (original != copied) + ":" + (copied.get(0) == retained) + ":" + (converter.get(copy) == converter.get(source)) + ":" + (copy.getDeprecated() == source.getDeprecated()) + ":" + (copy.getType() == Integer.class) + ":" + (converter.get(copy) == null));
        copied.add(null);
        System.out.println("copy-list=" + original.size() + ":" + copied.size() + ":" + (copied.get(1) == null));
        original.add("source-only");
        System.out.println("source-list=" + original.size() + ":" + copied.size() + ":" + (copied.get(0) == retained));
        DefaultParser parser = new DefaultParser();
        Method negative = DefaultParser.class.getDeclaredMethod("isNegativeNumber", String.class);
        negative.setAccessible(true);
        String[] samples = {"1.25", "NaN", "Infinity", "0x1.8p1", " 2.0 ", "bad", null};
        for (int index = 0; index < samples.length; index++) {
            String outcome;
            try {
                outcome = String.valueOf(negative.invoke(parser, samples[index]));
            } catch (InvocationTargetException error) {
                outcome = error.getCause().getClass().getName();
            }
            System.out.println("negative-" + index + "=" + outcome);
        }
    }
}
