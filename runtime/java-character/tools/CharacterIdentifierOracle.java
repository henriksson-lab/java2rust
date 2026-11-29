import java.nio.file.*;
import java.security.*;
import java.util.HexFormat;
public class CharacterIdentifierOracle {
 public static void main(String[] args) throws Exception {
  byte[] bits = new byte[8192]; int count = 0;
  for (int unit=0;unit<65536;unit++) {
   boolean member=Character.isJavaIdentifierPart((char)unit);
   if(member){bits[unit>>>3]|=(byte)(1<<(unit&7));count++;}
   if(unit>=0xD800 && unit<=0xDFFF && member)throw new AssertionError("surrogate="+unit);
  }
  Files.write(Path.of(args[0]),bits);
  System.out.println("java.runtime.version\t"+System.getProperty("java.runtime.version"));
  System.out.println("java.specification.version\t"+System.getProperty("java.specification.version"));
  System.out.println("true_count\t"+count);
  System.out.println("sha256\t"+HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bits)));
 }
}
