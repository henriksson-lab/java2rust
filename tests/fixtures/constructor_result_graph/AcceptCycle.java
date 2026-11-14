import java.time.Instant; import java.util.Date;
public class AcceptCycle {final boolean older;final Instant instant;
 public AcceptCycle(Date date,boolean older){this(date.toInstant(),older);}
 public AcceptCycle(Instant instant,boolean older){this.older=older;this.instant=instant;}
 public AcceptCycle(long millis,boolean older){this(Instant.ofEpochMilli(millis),older);}
}
