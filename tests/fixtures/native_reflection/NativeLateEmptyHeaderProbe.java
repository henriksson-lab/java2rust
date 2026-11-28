public class NativeLateEmptyHeaderProbe {
    public static class Base {
        private Object marker;
        private int counter;

        public Object getMarker() {
            return marker;
        }

        public void setMarker(Object value) {
            marker = value;
        }

        public int getCounter() {
            return counter;
        }

        public int bump() {
            return ++counter;
        }
    }

    public static class Child extends Base {
        public Child() {
        }
    }

    public static int run() throws Exception {
        Child ordinary = new Child();
        Child reflected = (Child) Child.class.getConstructor().newInstance();
        Child reflectedAgain = (Child) Class.forName("NativeLateEmptyHeaderProbe$Child")
                .getConstructor().newInstance();
        if (ordinary == reflected || ordinary == reflectedAgain || reflected == reflectedAgain) {
            return 1;
        }
        if (ordinary.getMarker() != null || reflected.getMarker() != null || reflectedAgain.getMarker() != null) {
            return 2;
        }
        if (ordinary.getCounter() != 0 || reflected.getCounter() != 0 || reflectedAgain.getCounter() != 0) {
            return 3;
        }

        Base ordinaryParent = ordinary;
        Base reflectedParent = reflected;
        Object ordinaryObject = ordinaryParent;
        Object reflectedObject = reflectedParent;
        Object reflectedAlias = reflectedObject;
        if (ordinaryObject != ordinary || reflectedObject != reflected || reflectedAlias != reflectedParent) {
            return 4;
        }
        if (ordinaryObject.getClass() != Child.class || reflectedObject.getClass() != Child.class
                || reflectedParent.getClass() != Child.class || reflectedAgain.getClass() != Child.class) {
            return 5;
        }
        if (ordinaryObject.equals(reflectedObject) || !reflectedObject.equals(reflectedAlias)) {
            return 6;
        }

        reflectedParent.setMarker(ordinaryObject);
        if (reflected.getMarker() != ordinaryObject || reflectedParent.getMarker() != ordinary) {
            return 7;
        }
        Object savedMarker = reflectedParent.getMarker();
        if (reflectedParent.bump() != 1 || reflected.getCounter() != 1) {
            return 8;
        }
        Child recovered = (Child) reflectedAlias;
        if (recovered != reflected || recovered.bump() != 2 || reflectedParent.getCounter() != 2) {
            return 9;
        }
        recovered.setMarker(null);
        if (reflectedParent.getMarker() != null || reflected.getMarker() != null) {
            return 10;
        }
        if (savedMarker != ordinaryObject || ((Child) savedMarker).bump() != 1
                || ordinaryParent.getCounter() != 1) {
            return 12;
        }
        if (ordinaryParent.getCounter() != 1 || ordinary.getMarker() != null
                || reflectedAgain.getCounter() != 0 || reflectedAgain.getMarker() != null) {
            return 11;
        }
        return 0;
    }
}
