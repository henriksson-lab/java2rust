import java.text.*;
import java.util.*;

public class CalendarProfiles {
    static final String PATTERN = "EEE MMM dd HH:mm:ss zzz yyyy";
    static String units(String value) {
        StringJoiner out = new StringJoiner(",");
        for (int i = 0; i < value.length(); i++) out.add(String.format(Locale.ROOT, "%04x", (int)value.charAt(i)));
        return out.toString();
    }
    static String input(Locale locale, String year) {
        DateFormatSymbols symbols = DateFormatSymbols.getInstance(locale);
        return symbols.getShortWeekdays()[Calendar.MONDAY] + " " + symbols.getShortMonths()[0]
            + " 01 00:00:00 UTC " + year;
    }
    static void parse(String label, Locale locale, String input) {
        SimpleDateFormat f = new SimpleDateFormat(PATTERN, locale);
        f.setTimeZone(TimeZone.getTimeZone("UTC"));
        Calendar calendar = f.getCalendar();
        int initialEra = calendar.get(Calendar.ERA);
        ParsePosition position = new ParsePosition(0);
        Date parsed = f.parse(input, position);
        if (parsed == null) {
            System.out.println("PARSE\t" + label + "\t" + locale.toLanguageTag() + "\t" + calendar.getCalendarType()
                + "\tFAIL\tindex=" + position.getIndex() + "\terror=" + position.getErrorIndex() + "\tunits=" + units(input));
        } else {
            GregorianCalendar utc = new GregorianCalendar(TimeZone.getTimeZone("UTC"), Locale.US);
            utc.setTime(parsed);
            System.out.println("PARSE\t" + label + "\t" + locale.toLanguageTag() + "\t" + calendar.getCalendarType()
                + "\tOK\tmillis=" + parsed.getTime() + "\tindex=" + position.getIndex() + "\terror=" + position.getErrorIndex()
                + "\tinitialEra=" + initialEra + "\tera=" + calendar.get(Calendar.ERA) + "\tyear=" + calendar.get(Calendar.YEAR)
                + "\tgregorian=" + utc.get(Calendar.ERA) + ":" + utc.get(Calendar.YEAR) + ":" + (utc.get(Calendar.MONTH)+1) + ":" + utc.get(Calendar.DAY_OF_MONTH)
                + "\tunits=" + units(input));
        }
    }
    static String digits(String input, int zero) {
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < input.length(); i++) {
            char c = input.charAt(i);
            out.append(c >= '0' && c <= '9' ? (char)(zero + c - '0') : c);
        }
        return out.toString();
    }
    public static void main(String[] args) {
        TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
        for (String tag : new String[]{"en-US", "th-TH", "ja-JP-u-ca-japanese", "ar-EG"}) {
            Locale locale = Locale.forLanguageTag(tag);
            DateFormatSymbols symbols = DateFormatSymbols.getInstance(locale);
            DecimalFormat numbers = (DecimalFormat) NumberFormat.getIntegerInstance(locale);
            Calendar calendar = Calendar.getInstance(TimeZone.getTimeZone("UTC"), locale);
            System.out.println("PROFILE\t" + tag + "\tcalendar=" + calendar.getCalendarType()
                + "\tzero=" + (int)DecimalFormatSymbols.getInstance(locale).getZeroDigit()
                + "\tnegativePrefix=" + units(numbers.getNegativePrefix()) + "\tnegativeSuffix=" + units(numbers.getNegativeSuffix())
                + "\tpositivePrefix=" + units(numbers.getPositivePrefix()) + "\tpositiveSuffix=" + units(numbers.getPositiveSuffix())
                + "\tjanShort=" + units(symbols.getShortMonths()[0]) + "\tmonShort=" + units(symbols.getShortWeekdays()[2])
                + "\tinitialEra=" + calendar.get(Calendar.ERA));
            for (String year : new String[]{"2024", "24", "0", "-1", "1", "6", "2567"}) {
                parse("year-" + year, locale, input(locale, year));
            }
            for (int zero : new int[]{'0', 0x0660, 0x0966, 0x0e50, 0xff10}) {
                parse("digits-" + Integer.toHexString(zero), locale, digits(input(locale, "1970"), zero));
            }
            String negative = numbers.getNegativePrefix() + "1" + numbers.getNegativeSuffix();
            parse("locale-negative", locale, input(locale, negative));
            parse("locale-negative-native-digits", locale, digits(input(locale, negative), DecimalFormatSymbols.getInstance(locale).getZeroDigit()));
            parse("plus-one", locale, input(locale, "+1"));
            parse("unicode-minus-one", locale, input(locale, "\u22121"));
        }
        Locale us = Locale.US;
        parse("supplementary-math-digits", us, input(us, "\ud835\udfd9\ud835\udfdf\ud835\udfdf\ud835\udfd8"));
        parse("us-alm-minus", us, input(us, "\u061c-1"));
    }
}
