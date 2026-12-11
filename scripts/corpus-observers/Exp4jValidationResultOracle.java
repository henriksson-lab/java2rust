import java.util.ArrayList;
import java.util.List;
import net.objecthunter.exp4j.ValidationResult;

public final class Exp4jValidationResultOracle {
    public static void main(String[] args) {
        List<String> errors = new ArrayList<>();
        ValidationResult result = new ValidationResult(false, errors);
        System.out.println("initial=" + result.isValid() + "|" + (result.getErrors() == errors)
                + "|" + result.getErrors().size());
        errors.add("first error");
        System.out.println("input-mutation=" + result.getErrors().get(0));
        result.getErrors().add("second error");
        System.out.println("output-mutation=" + errors.size() + "|" + errors.get(1));
        ValidationResult noErrors = new ValidationResult(true, null);
        System.out.println("nullable=" + noErrors.isValid() + "|" + (noErrors.getErrors() == null));
        ValidationResult success = ValidationResult.SUCCESS;
        System.out.println("singleton=" + (success == ValidationResult.SUCCESS) + "|" + success.isValid()
                + "|" + (success.getErrors() == null) + "|" + (success == noErrors));
    }
}
