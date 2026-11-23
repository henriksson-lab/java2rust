// Functional observations only: no JDK implementation source is copied.
// Called by export-java-date-data.py under its pinned provider/environment profile.
import java.io.*;
import java.nio.file.*;
import java.text.*;
import java.time.zone.ZoneRulesProvider;
import java.util.*;

class ExportJavaDateData {
    static void text(DataOutputStream out, String value) throws IOException {
        out.writeInt(value.length());
        for (int i = 0; i < value.length(); i++) out.writeChar(value.charAt(i));
    }
    static void array(DataOutputStream out, String[] values) throws IOException {
        out.writeInt(values.length);
        for (String value : values) text(out, value);
    }
    public static void main(String[] args) throws Exception {
        if (Runtime.version().feature() != 19) throw new IllegalStateException("JDK 19 required");
        Locale[] locales = DateFormatSymbols.getAvailableLocales();
        Arrays.sort(locales, Comparator.comparing(Locale::toLanguageTag).thenComparing(Locale::toString));
        try (DataOutputStream out = new DataOutputStream(new BufferedOutputStream(
                Files.newOutputStream(Path.of(args[0]))))) {
            out.writeInt(locales.length);
            for (Locale locale : locales) {
                DateFormatSymbols symbols = DateFormatSymbols.getInstance(locale);
                text(out, locale.toLanguageTag());
                text(out, locale.toString());
                text(out, Calendar.getInstance(TimeZone.getTimeZone("UTC"), locale).getCalendarType());
                out.writeChar(DecimalFormatSymbols.getInstance(locale).getZeroDigit());
                for (String[] values : new String[][] {symbols.getMonths(), symbols.getShortMonths(),
                        symbols.getWeekdays(), symbols.getShortWeekdays(), symbols.getEras(),
                        symbols.getAmPmStrings()}) array(out, values);
                String[][] zones = symbols.getZoneStrings();
                out.writeInt(zones.length);
                for (String[] row : zones) array(out, row);
            }
        }
        System.out.println("java.runtime.version=" + System.getProperty("java.runtime.version"));
        System.out.println("java.vendor=" + System.getProperty("java.vendor"));
        System.out.println("java.locale.providers=" + System.getProperty("java.locale.providers"));
        System.out.println("tzdb=" + ZoneRulesProvider.getVersions("UTC").keySet());
        System.out.println("locale.count=" + locales.length);
        System.out.println("calendar.types=" + new TreeSet<>(Calendar.getAvailableCalendarTypes()));
    }
}
