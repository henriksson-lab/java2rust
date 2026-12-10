import java.util.Iterator;
import java.util.function.Consumer;

public final class CloseAtEndSourceCallOracle {
    public static void main(String[] args) {
        IllegalStateException expected = new IllegalStateException("iterator failed");
        CloseAtEndSourceCall source = new CloseAtEndSourceCall(expected);
        Iterator<Integer> first = CloseAtEndSourceCall.delegate(source);
        Iterator<Integer> second = CloseAtEndSourceCall.delegate(source);
        int[] closes = {0};
        Iterator<Integer> wrapper = CloseAtEndSourceCall.wrap(first, () -> closes[0]++);
        boolean hasFailure = false;
        try { wrapper.hasNext(); }
        catch (IllegalStateException thrown) { hasFailure = thrown == expected; }
        wrapper.forEachRemaining(null);
        int[] sum = {0};
        Consumer<Number> consumer = number -> {
            if (number == null) sum[0]--; else sum[0] += number.intValue();
        };
        boolean bulkFailure = false;
        try { CloseAtEndSourceCall.drain(wrapper, consumer); }
        catch (IllegalStateException thrown) { bulkFailure = thrown == expected; }
        System.out.println((first == second) + "|" + hasFailure + "|" + bulkFailure + "|" + sum[0] + "|" + closes[0]);
    }
}
