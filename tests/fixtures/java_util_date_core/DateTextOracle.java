import java.util.*;

public class DateTextOracle {
    static String units(String value) {
        StringJoiner out = new StringJoiner(",");
        for (char unit : value.toCharArray()) out.add(String.format(Locale.ROOT, "%04x", (int) unit));
        return out.toString();
    }
    static void emit(String label, long millis, String zoneId) {
        TimeZone zone = TimeZone.getTimeZone(zoneId);
        TimeZone.setDefault(zone);
        Date date = new Date(millis);
        String name = zone.getDisplayName(zone.inDaylightTime(date), TimeZone.SHORT, Locale.US);
        System.out.println(label + "|" + millis + "|" + zone.getOffset(millis) + "|"
            + units(name) + "|" + units(date.toString()) + "|" + date.hashCode());
    }
    static long year(int astronomicalYear) {
        GregorianCalendar calendar = new GregorianCalendar(TimeZone.getTimeZone("UTC"), Locale.US);
        calendar.clear();
        calendar.set(Calendar.ERA, astronomicalYear > 0 ? GregorianCalendar.AD : GregorianCalendar.BC);
        calendar.set(Calendar.YEAR, astronomicalYear > 0 ? astronomicalYear : 1 - astronomicalYear);
        calendar.set(Calendar.MONTH, Calendar.JANUARY);
        calendar.set(Calendar.DAY_OF_MONTH, 1);
        return calendar.getTimeInMillis();
    }
    public static void main(String[] args) {
        Locale.setDefault(Locale.Category.FORMAT, Locale.FRANCE);
        Locale.setDefault(Locale.Category.DISPLAY, Locale.JAPAN);
        for (long millis : new long[] {0, -1, 1234, 1700000000123L, Long.MIN_VALUE, Long.MAX_VALUE}) {
            emit("epoch", millis, "UTC");
        }
        for (int y : new int[] {-2, -1, 0, 1, 4, 100, 400, 1500, 1582, 1583}) {
            emit("year" + y, year(y), "UTC");
        }
        long cutover = -12219292800000L;
        for (String zone : new String[] {"UTC", "America/New_York", "Asia/Shanghai", "GMT+14:00", "GMT-12:00"}) {
            for (long delta : new long[] {-43200000, -1, 0, 43200000}) {
                emit("cutover" + delta, cutover + delta, zone);
            }
        }
        for (String zone : new String[] {"America/New_York", "Asia/Shanghai"}) {
            emit("modernWinter", 1609459200000L, zone);
            emit("modernSummer", 1625097600000L, zone);
        }
        Date value = new Date(0);
        TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
        String first = value.toString(), second = value.toString();
        Date alias = value, separate = new Date(0), cloned = (Date) value.clone();
        System.out.println("owner|" + (value == alias) + "|" + (value == separate) + "|" + (value == cloned)
            + "|" + value.equals(separate) + "|" + value.equals(cloned) + "|" + (first == second));
        alias.setTime(1234);
        System.out.println("mutation|" + value.getTime() + "|" + separate.getTime() + "|" + cloned.getTime());
    }
}
