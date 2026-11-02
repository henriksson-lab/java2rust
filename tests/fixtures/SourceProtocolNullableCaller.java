public class SourceProtocolNullableCaller {
 public static void main(String[] args) {
  SourceProtocolItemProjectionProbe.Cursor cursor=new SourceProtocolItemProjectionProbe.Cursor(0,2,null,false);
  int[] seen={0};
  if (!cursor.tryAdvance(value->{if(value!=null)throw new AssertionError("null advance");seen[0]++;}))throw new AssertionError("advance");
  cursor.forEachRemaining(value->{if(value!=null)throw new AssertionError("null bulk");seen[0]++;});
  if (seen[0]!=2 || cursor.estimateSize()!=0)throw new AssertionError("null state");
  System.out.println("source-protocol-null=ok");
 }
}
