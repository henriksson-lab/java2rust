import java.io.DataOutputStream;
import java.io.FileOutputStream;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Map;
import java.util.TimeZone;
import java.util.TreeMap;

/** Decoded observations, not a copy of the JDK timezone implementation. */
class ExportJavaLegacyZoneData {
    private static Class<?> zoneInfo;

    private static Object field(Object value, String name) throws Exception {
        Field field = zoneInfo.getDeclaredField(name);
        field.setAccessible(true);
        return field.get(value);
    }

    private static void string(DataOutputStream out, String value) throws Exception {
        byte[] bytes = value.getBytes(StandardCharsets.UTF_8);
        out.writeInt(bytes.length);
        out.write(bytes);
    }

    private static void array(DataOutputStream out, long[] values) throws Exception {
        out.writeInt(values == null ? -1 : values.length);
        if (values != null) for (long value : values) out.writeLong(value);
    }

    private static void array(DataOutputStream out, int[] values) throws Exception {
        out.writeInt(values == null ? -1 : values.length);
        if (values != null) for (int value : values) out.writeInt(value);
    }

    @SuppressWarnings("unchecked")
    public static void main(String[] args) throws Exception {
        if (!"false".equals(System.getProperty("sun.timezone.ids.oldmapping"))) {
            throw new IllegalStateException("explicit oldmapping=false required");
        }
        zoneInfo = Class.forName("sun.util.calendar.ZoneInfo");
        String version = (String) Class.forName("sun.util.calendar.ZoneInfoFile")
            .getMethod("getVersion").invoke(null);
        if (!"2022f".equals(version)) throw new IllegalStateException("unexpected tzdb " + version);
        String[] ids = TimeZone.getAvailableIDs();
        Arrays.sort(ids);
        Map<String, String> aliases = new TreeMap<>((Map<String, String>) zoneInfo
            .getMethod("getAliasTable").invoke(null));
        if (ids.length != 630 || aliases.size() != 266) {
            throw new IllegalStateException("unexpected exact inventory");
        }
        try (DataOutputStream out = new DataOutputStream(new FileOutputStream(args[0]))) {
            out.writeInt(0x4a5a4c31);
            string(out, version);
            out.writeInt(ids.length);
            for (String id : ids) {
                TimeZone value = TimeZone.getTimeZone(id);
                if (value.getClass() != zoneInfo || !id.equals(value.getID())) {
                    throw new IllegalStateException("unsupported or fallback zone " + id);
                }
                string(out, id);
                out.writeInt((int) field(value, "rawOffset"));
                out.writeInt((int) field(value, "rawOffsetDiff"));
                out.writeInt((int) field(value, "dstSavings"));
                out.writeInt((int) field(value, "checksum"));
                out.writeBoolean((boolean) field(value, "willGMTOffsetChange"));
                array(out, (long[]) field(value, "transitions"));
                array(out, (int[]) field(value, "offsets"));
                array(out, (int[]) field(value, "simpleTimeZoneParams"));
            }
            out.writeInt(aliases.size());
            for (Map.Entry<String, String> entry : aliases.entrySet()) {
                string(out, entry.getKey());
                string(out, entry.getValue());
            }
        }
        System.out.println("tzdb|" + version);
        System.out.println("export|zones=" + ids.length + "|aliases=" + aliases.size());
    }
}
