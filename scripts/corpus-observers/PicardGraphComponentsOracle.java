import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import picard.util.GraphUtils;

public final class PicardGraphComponentsOracle {
    private static void components(String label, GraphUtils.Graph<String> graph) {
        Map<String, Integer> cluster = graph.cluster();
        List<Integer> inInsertionOrder = new ArrayList<>();
        for (String node : graph.getNodes()) {
            inInsertionOrder.add(cluster.get(node));
        }
        System.out.println(label + "=" + inInsertionOrder + "|" + cluster.size());
    }

    public static void main(String[] args) {
        GraphUtils.Graph<String> graph = new GraphUtils.Graph<>();
        List<String> liveNodes = graph.getNodes();
        components("empty", graph);
        String first = new String("first");
        String equal = new String("first");
        System.out.println("duplicate=" + graph.addNode(first) + "|" + graph.addNode(equal)
                + "|" + (liveNodes.get(0) == first));
        graph.addNode("isolated");
        graph.addEdge(first, "second");
        graph.addEdge("third", "fourth");
        graph.addEdge("second", "third");
        graph.addEdge("second", "third");
        graph.addEdge("isolated", "isolated");
        System.out.println("order=" + liveNodes);
        components("joined", graph);
        components("repeat", graph);
        graph.addEdge("fourth", "isolated");
        components("all", graph);
        try {
            liveNodes.add("invalid");
            throw new AssertionError("node view was mutable");
        } catch (UnsupportedOperationException ex) {
            System.out.println("unmodifiable=" + liveNodes.size());
        }
    }
}
