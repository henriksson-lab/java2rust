// Functional observations only; no JDK implementation source is copied.
import java.io.*;
import java.lang.reflect.*;
import java.nio.file.*;
import java.text.*;
import java.util.*;

class ExportJavaDateProfileData {
    static void text(DataOutputStream out, String value) throws IOException {
        out.writeInt(value.length());
        for (int i = 0; i < value.length(); i++) out.writeChar(value.charAt(i));
    }
    static Object call(Class<?> owner, Object receiver, String method) throws Exception {
        return owner.getMethod(method).invoke(receiver);
    }
    public static void main(String[] args) throws Exception {
        if (Runtime.version().feature() != 19) throw new IllegalStateException("JDK19 required");
        if (System.getProperty("jdk.calendar.japanese.supplemental.era") != null) {
            throw new IllegalStateException("supplemental Japanese era is outside pinned profile");
        }
        Method minusText = DecimalFormatSymbols.class.getDeclaredMethod("getMinusSignText");
        minusText.setAccessible(true);
        Locale[] locales = DateFormatSymbols.getAvailableLocales();
        Arrays.sort(locales, Comparator.comparing(Locale::toLanguageTag).thenComparing(Locale::toString));
        if (locales.length != 1034) throw new IllegalStateException("unexpected locale inventory");
        Class<?> systemClass = Class.forName("sun.util.calendar.CalendarSystem");
        Class<?> eraClass = Class.forName("sun.util.calendar.Era");
        Class<?> dateClass = Class.forName("sun.util.calendar.CalendarDate");
        Object system = systemClass.getMethod("forName", String.class).invoke(null, "japanese");
        Object[] eras = (Object[]) systemClass.getMethod("getEras").invoke(system);
        try (DataOutputStream out = new DataOutputStream(new BufferedOutputStream(Files.newOutputStream(Path.of(args[0]))))) {
            out.writeInt(0x46504632); // FPF2; UTF16 lengths are code units, all integers BE.
            out.writeInt(locales.length);
            for (Locale locale : locales) {
                SimpleDateFormat formatter = new SimpleDateFormat("EEE MMM dd HH:mm:ss zzz yyyy", locale);
                NumberFormat number = formatter.getNumberFormat();
                if (!(number instanceof DecimalFormat)) throw new IllegalStateException("unsupported number provider " + locale);
                DecimalFormat decimal = (DecimalFormat) number;
                Calendar calendar = formatter.getCalendar();
                text(out, locale.toLanguageTag());
                text(out, locale.toString());
                text(out, calendar.getCalendarType());
                text(out, calendar.getClass().getName());
                text(out, number.getClass().getName());
                out.writeBoolean(number.isParseIntegerOnly());
                out.writeBoolean(number.isGroupingUsed());
                text(out, decimal.getPositivePrefix());
                text(out, decimal.getPositiveSuffix());
                text(out, decimal.getNegativePrefix());
                text(out, decimal.getNegativeSuffix());
                DecimalFormatSymbols symbols = decimal.getDecimalFormatSymbols();
                if (!decimal.getNegativePrefix().equals(minusText.invoke(symbols))) {
                    throw new IllegalStateException("integer minus text differs from prefix " + locale);
                }
                text(out, symbols.getExponentSeparator());
                text(out, symbols.getNaN());
                text(out, symbols.getInfinity());
                out.writeChar(symbols.getMinusSign());
                Map<String, Integer> names = calendar.getDisplayNames(Calendar.YEAR, Calendar.LONG, locale);
                if (names == null) out.writeInt(-1);
                else {
                    TreeMap<String, Integer> sorted = new TreeMap<>(names);
                    out.writeInt(sorted.size());
                    for (Map.Entry<String, Integer> entry : sorted.entrySet()) {
                        text(out, entry.getKey());
                        out.writeInt(entry.getValue());
                    }
                }
            }
            // Export selection inputs, never a currently selected era/clock.
            out.writeInt(eras.length);
            for (int i = 0; i < eras.length; i++) {
                Object era = eras[i];
                out.writeInt(i + 1); // JapaneseImperialCalendar synthetic BeforeMeiji is0.
                text(out, (String) call(eraClass, era, "getName"));
                text(out, (String) call(eraClass, era, "getAbbreviation"));
                out.writeLong((long) eraClass.getMethod("getSince", TimeZone.class).invoke(era, new Object[] {null}));
                out.writeBoolean((boolean) call(eraClass, era, "isLocalTime"));
                Object date = call(eraClass, era, "getSinceDate");
                for (String field : new String[] {"getYear", "getMonth", "getDayOfMonth", "getHours", "getMinutes", "getSeconds", "getMillis"}) {
                    out.writeInt((int) call(dateClass, date, field));
                }
            }
        }
        System.out.println("locale.count=" + locales.length);
        System.out.println("japanese.era.count=" + eras.length);
        System.out.println("japanese.supplemental.era=absent");
    }
}
