// Independent original-Java observer. Execution not yet verified.
package org.apache.commons.cli;
import java.util.Arrays;
import java.util.Properties;

public class PublicParseOracle {
    static String hex(String value) {
        if (value == null) return "-";
        StringBuilder text = new StringBuilder();
        for (char unit : value.toCharArray()) text.append(String.format("%04x", (int) unit));
        return text.toString();
    }
    static String values(String[] values) {
        if (values == null) return "-";
        String[] encoded = new String[values.length];
        for (int i = 0; i < values.length; i++) encoded[i] = hex(values[i]);
        return Arrays.toString(encoded);
    }
    static Options options() {
        Options options = new Options();
        options.addOption("o", "output", true, "out");
        options.addOption("v", "verbose", false, "verbose");
        options.addOption("n", "number", true, "number");
        options.addRequiredOption("r", "required", true, "required");
        return options;
    }
    static Option processed(CommandLine line, String name) {
        for (Option option : line.getOptions()) if (name.equals(option.getOpt())) return option;
        throw new AssertionError("missing processed option " + name);
    }
    public static void main(String[] args) throws Exception {
        DefaultParser parser = new DefaultParser();
        Options options = options();
        String raw = new String("raw");
        String number = new String("-3");
        CommandLine first = parser.parse(options, new String[]{"-r","yes","-v","--output",raw,"-n",number,"tail"});
        System.out.println("normal=" + first.hasOption("v") + ":" + hex(first.getOptionValue("o")) + ":" + hex(first.getOptionValue("n")) + ":" + values(first.getArgs()));
        Option canonical = options.getOption("o");
        Option parsed = processed(first,"o");
        System.out.println("aliases=" + (parsed != canonical) + ":" + (parsed.getValuesList() != canonical.getValuesList()) + ":" + (first.getOptionValue("o") == raw) + ":" + (first.getOptionValue("n") == number) + ":" + canonical.getValuesList().size());
        CommandLine second = parser.parse(options, new String[]{"--required=two","--output=\"B\""});
        System.out.println("reuse=" + (first != second) + ":" + second.hasOption("v") + ":" + hex(second.getOptionValue("n")) + ":" + hex(second.getOptionValue("o")) + ":" + hex(first.getOptionValue("o")) + ":" + canonical.getValuesList().size());
        first.getArgList().add("late");
        parsed.getValuesList().add(null);
        System.out.println("mutable=" + values(first.getArgs()) + ":" + values(first.getOptionValues(parsed)) + ":" + values(second.getArgs()) + ":" + canonical.getValuesList().size());
        try { parser.parse(options,new String[]{"--unknown"}); throw new AssertionError(); }
        catch (UnrecognizedOptionException error) { System.out.println("unknown=" + hex(error.getMessage()) + ":" + hex(error.getOption())); }
        try { parser.parse(options,new String[]{"-r","yes","-o"}); throw new AssertionError(); }
        catch (MissingArgumentException error) { System.out.println("missing-value=" + hex(error.getMessage()) + ":" + hex(error.getOption().getOpt()) + ":" + (error.getOption() != canonical)); }
        try { parser.parse(options,new String[0]); throw new AssertionError(); }
        catch (MissingOptionException error) { System.out.println("missing-required=" + hex(error.getMessage()) + ":" + error.getMissingOptions().size()); }
        CommandLine recovered = parser.parse(options,new String[]{"-r","ok","--output","\"C\""});
        System.out.println("recovered=" + hex(recovered.getOptionValue("o")) + ":" + values(recovered.getArgs()) + ":" + recovered.hasOption("v"));
        CommandLine continued = parser.parse(options,new String[]{"-r","yes","tail","-v"});
        CommandLine stopped = parser.parse(options,new String[]{"-r","yes","tail","-v"},true);
        System.out.println("non-option=" + continued.hasOption("v") + ":" + values(continued.getArgs()) + ":" + stopped.hasOption("v") + ":" + values(stopped.getArgs()));
        CommandLine nullable = parser.parse(new Options(), (String[]) null);
        System.out.println("null-array=" + nullable.getOptions().length + ":" + nullable.getArgs().length);
        Options defaults = options();
        String existing = new String("existing");
        defaults.getOption("o").getValuesList().add(existing);
        Properties properties = new Properties();
        properties.setProperty("r","from-properties");
        properties.setProperty("o","ignored-new-property");
        properties.setProperty("v","yes");
        CommandLine withDefaults = parser.parse(defaults,new String[0],properties);
        System.out.println("properties=" + hex(withDefaults.getOptionValue("r")) + ":" + hex(withDefaults.getOptionValue("o")) + ":" + withDefaults.hasOption("v") + ":" + (withDefaults.getOptionValue("o") == existing) + ":" + defaults.getOption("o").getValuesList().size());
    }
}
