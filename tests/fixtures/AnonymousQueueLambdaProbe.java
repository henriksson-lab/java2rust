import java.util.PriorityQueue;
public class AnonymousQueueLambdaProbe {
    public static void main(String[] args) {
        PriorityQueue<Integer> queue = new PriorityQueue<Integer>((a,b) -> a-b) {
            @Override public int size() { return 77; }
        };
        System.out.println(queue.size());
    }
}
