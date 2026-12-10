import htsjdk.samtools.SAMException;
import htsjdk.samtools.util.DateParser;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;

public final class HtsjdkDateParserOracle {
    public static void main(String[] args) {
        Locale.setDefault(Locale.ROOT);
        TimeZone.setDefault(TimeZone.getTimeZone("Pacific/Honolulu"));
        String[] cases = {"", "1970", "1970-01", "1970-01-01", "1970-01-01T00:00Z",
                "1970-01-01T05:30+05:30", "1970-01-01T05:30+0530", "1969-12-31T23:59:59.987Z",
                "2000-02-29T23:59:59.7-0030", "1900-02-29", "1582-10-10",
                "2001-02-03T04:05:06.0019Z", "2001-02-03T04:05:06.Z",
                "2001-02-03T04:05:", "2001-02-03T04:05x", "2001-02-03T04:05+",
                "invalid", "2001-02/03", null};
        for (int index = 0; index < cases.length; index++) {
            try {
                Date date = DateParser.parse(cases[index]);
                System.out.printf("accepted=%d|%d|%s%n", index, date.getTime(), DateParser.getIsoDate(date));
            } catch (RuntimeException ex) {
                System.out.printf("rejected=%d|%s|%s|%s%n", index, ex.getClass().getName(),
                        ex.getMessage(), ex.getCause() == null);
            }
        }
        RuntimeException cause = new IllegalStateException("cause");
        SAMException wrapped = new DateParser.InvalidDateException("wrapper", cause);
        System.out.println("cause=" + wrapped.getMessage() + "|" + (wrapped.getCause() == cause));
    }
}
