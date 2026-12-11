package net.objecthunter.exp4j;

public final class Exp4jArrayStackOracle {
    public static void main(String[] args) {
        ArrayStack stack = new ArrayStack(1);
        System.out.println("initial=" + stack.isEmpty() + "|" + stack.size());
        try {
            stack.peek();
        } catch (java.util.EmptyStackException ex) {
            System.out.println("peek-error=" + ex.getClass().getName());
        }
        try {
            stack.pop();
        } catch (java.util.EmptyStackException ex) {
            System.out.println("pop-error=" + ex.getClass().getName());
        }
        double[] input = {-0.0, 3.125, Double.POSITIVE_INFINITY, Double.NaN, -4.25, 0.0};
        for (double value : input) {
            stack.push(value);
            System.out.println("push=" + stack.size() + "|" + bits(stack.peek()));
        }
        while (!stack.isEmpty()) {
            double value = stack.pop();
            System.out.println("pop=" + bits(value) + "|" + stack.size());
        }
        stack.push(2.5);
        System.out.println("reuse=" + bits(stack.pop()) + "|" + stack.isEmpty());
        ArrayStack defaultStack = new ArrayStack();
        defaultStack.push(0.25);
        System.out.println("default=" + bits(defaultStack.pop()));
        try {
            new ArrayStack(0);
        } catch (IllegalArgumentException ex) {
            System.out.println("capacity-error=" + ex.getClass().getName() + "|" + ex.getMessage());
        }
    }

    private static String bits(double v) {
        return Long.toHexString(Double.doubleToLongBits(v));
    }
}
