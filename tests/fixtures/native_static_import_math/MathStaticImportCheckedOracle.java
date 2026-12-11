public final class MathStaticImportCheckedOracle {
    public static void main(String[] args) {
        System.out.println("pow=" + MathStaticImportChecked.powerWithTrace());
        System.out.println("nested=" + MathStaticImportChecked.nested());
        System.out.println("integral=" + MathStaticImportChecked.intAbs(Integer.MIN_VALUE)
                + "|" + MathStaticImportChecked.longAbs(Long.MIN_VALUE));
        System.out.println("signedZero=" + Float.floatToRawIntBits(MathStaticImportChecked.floatAbs(-0.0f))
                + "|" + Double.doubleToRawLongBits(MathStaticImportChecked.doubleAbs(-0.0)));
        System.out.println("shadow=" + MathStaticImportChecked.Shadow.ownAbs(-3.0));
    }
}
