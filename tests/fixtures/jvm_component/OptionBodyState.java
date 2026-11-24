// Mechanical JVM storage for selected primitive Option bodies. This class is
// deliberately not org.apache.commons.cli.Option and contains no CLI algorithm.
public class OptionBodyState {
    public int argCount = -1;
    public boolean optionalArg;
    public boolean required;
    public char valueSeparator;

    public void mutateFromJava() {
        argCount = 73;
        optionalArg = true;
        required = false;
        valueSeparator = '\udfff';
    }
}
