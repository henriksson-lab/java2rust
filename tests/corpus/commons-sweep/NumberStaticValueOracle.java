public class NumberStaticValueOracle {
    public static void main(String[] args) throws Exception {
        SourceNumberProviderProbe.Mutable owner = SourceNumberProviderProbe.make(7);
        NumberStaticValueProbe.publish(owner);
        System.out.println(NumberStaticValueProbe.same(owner));
        SourceNumberProviderProbe.assign(owner, 17);
        long[] result = new long[1];
        Thread worker = new Thread(() -> result[0] = NumberStaticValueProbe.consume());
        worker.start();
        worker.join();
        System.out.println(result[0]);
        System.out.println(SourceNumberProviderProbe.reads(owner));
        SourceNumberProviderProbe.reenter(owner);
        Number taken = NumberStaticValueProbe.take();
        System.out.println(taken == owner && NumberStaticValueProbe.peek() == null);
        System.out.println(taken.byteValue());
        System.out.println(SourceNumberProviderProbe.reads(owner));
        SourceNumberProviderProbe.fail(owner);
        boolean caught = false;
        try { taken.intValue(); } catch (IllegalStateException expected) { caught = true; }
        System.out.println(caught);
        System.out.println(SourceNumberProviderProbe.reads(owner));
    }
}
