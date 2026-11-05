public class NullableSourceGetterBoundaryProbe {
    static Object[] synchronizedValues;
    static final class LocalCell {
        String name;
        LocalCell peer;
        LocalCell(String value) { name = value; }
        String label() { return name; }
        String readPeer() { return peer == null ? "absent" : peer.label(); }
        String readExplicit() { return this.peer == null ? "absent" : this.peer.label(); }
        String requirePeer() { return peer.label(); }
        String parameter(LocalCell peer) { return peer == null ? "parameter-null" : peer.label(); }
        String local() { LocalCell peer = new LocalCell("local"); return peer.label(); }
    }
    static final class SyncCell {
        String name;
        SyncCell peer;
        SyncCell(String value) { name = value; }
        String label() { return name; }
        String readPeer() { return peer == null ? "absent" : peer.label(); }
        String requirePeer() { return peer.label(); }
    }
    public static int run() {
        LocalCell cell = new LocalCell("local-value");
        Object[] retained = {cell};
        if (retained[0] != cell) return 1;
        cell.peer = cell;
        String original = cell.name;
        if (cell.readPeer() != original || cell.readExplicit() != original) return 2;
        if (!cell.parameter(null).equals("parameter-null") || !cell.local().equals("local")) return 3;
        cell.name = null;
        if (cell.readPeer() != null || cell.readExplicit() != null) return 4;
        cell.peer = null;
        if (!cell.readPeer().equals("absent")) return 5;
        try { cell.requirePeer(); return 6; } catch (NullPointerException expected) { }
        synchronizedValues = new Object[]{new SyncCell("sync-value")};
        SyncCell sync = (SyncCell) synchronizedValues[0];
        sync.peer = sync;
        String syncOriginal = sync.name;
        if (sync.readPeer() != syncOriginal) return 7;
        sync.name = null;
        if (sync.readPeer() != null) return 8;
        sync.peer = null;
        if (!sync.readPeer().equals("absent")) return 9;
        try { sync.requirePeer(); return 10; } catch (NullPointerException expected) { }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
