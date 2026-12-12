public final class JtsAssertFullCallerOracle {
    public static void main(String[] args) {
        String[] cases = {"true", "true-message", "false", "false-message", "equals-success",
                "equals-failure", "equals-failure-no-message", "equals-null-receiver", "never",
                "never-message"};
        for (int scenario = 0; scenario < cases.length; ++scenario) {
            System.out.println(cases[scenario] + "=" + JtsAssertFullCaller.observe(scenario));
        }
        System.out.println("construct=" + JtsAssertFullCaller.constructors());
    }
}
