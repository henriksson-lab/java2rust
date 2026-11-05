public class QualifiedStringIdentityProbe {
  public static void main(java.lang.String[] args) {
    java.lang.String left = new java.lang.String("same");
    java.lang.String right = new java.lang.String("same");
    java.lang.String alias = left;
    System.out.println(left != right);
    System.out.println(left == alias);
    System.out.println(left == left);
    System.out.println(left.equals(right));
  }
}
