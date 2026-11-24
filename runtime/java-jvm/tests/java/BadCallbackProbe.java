public class BadCallbackProbe {
    // Same descriptor, wrong instance/static contract must refuse before binding.
    public native Object invoke(int operation, Object receiver, Object[] slots);
}
