package org.apache.commons.numbers.gamma;

/** Calls original production APIs; output records exact IEEE bits and exception classes. */
public class GammaContractsOracle {
    static void out(String label, double value) {
        System.out.println(label + "=" + Double.doubleToLongBits(value));
    }
    public static void main(String[] args) {
        try { out("Gamma.0", Gamma.value(-2.5)); }
        catch (RuntimeException ex) { System.out.println("Gamma.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Gamma.1", Gamma.value(-0.5)); }
        catch (RuntimeException ex) { System.out.println("Gamma.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Gamma.2", Gamma.value(-0.0)); }
        catch (RuntimeException ex) { System.out.println("Gamma.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Gamma.3", Gamma.value(0.0)); }
        catch (RuntimeException ex) { System.out.println("Gamma.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Gamma.4", Gamma.value(0.25)); }
        catch (RuntimeException ex) { System.out.println("Gamma.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Gamma.5", Gamma.value(0.5)); }
        catch (RuntimeException ex) { System.out.println("Gamma.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Gamma.6", Gamma.value(1.0)); }
        catch (RuntimeException ex) { System.out.println("Gamma.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Gamma.7", Gamma.value(2.0)); }
        catch (RuntimeException ex) { System.out.println("Gamma.7=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Gamma.8", Gamma.value(10.0)); }
        catch (RuntimeException ex) { System.out.println("Gamma.8=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Gamma.9", Gamma.value(Double.NaN)); }
        catch (RuntimeException ex) { System.out.println("Gamma.9=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Gamma.10", Gamma.value(Double.POSITIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("Gamma.10=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Gamma.11", Gamma.value(Double.NEGATIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("Gamma.11=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.0", LogGamma.value(-2.5)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.1", LogGamma.value(-0.5)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.2", LogGamma.value(-0.0)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.3", LogGamma.value(0.0)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.4", LogGamma.value(0.25)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.5", LogGamma.value(0.5)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.6", LogGamma.value(1.0)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.7", LogGamma.value(2.0)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.7=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.8", LogGamma.value(10.0)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.8=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.9", LogGamma.value(Double.NaN)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.9=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.10", LogGamma.value(Double.POSITIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.10=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.11", LogGamma.value(Double.NEGATIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.11=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Digamma.0", Digamma.value(-2.5)); }
        catch (RuntimeException ex) { System.out.println("Digamma.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Digamma.1", Digamma.value(-0.5)); }
        catch (RuntimeException ex) { System.out.println("Digamma.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Digamma.2", Digamma.value(-0.0)); }
        catch (RuntimeException ex) { System.out.println("Digamma.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Digamma.3", Digamma.value(0.0)); }
        catch (RuntimeException ex) { System.out.println("Digamma.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Digamma.4", Digamma.value(0.25)); }
        catch (RuntimeException ex) { System.out.println("Digamma.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Digamma.5", Digamma.value(0.5)); }
        catch (RuntimeException ex) { System.out.println("Digamma.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Digamma.6", Digamma.value(1.0)); }
        catch (RuntimeException ex) { System.out.println("Digamma.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Digamma.7", Digamma.value(2.0)); }
        catch (RuntimeException ex) { System.out.println("Digamma.7=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Digamma.8", Digamma.value(10.0)); }
        catch (RuntimeException ex) { System.out.println("Digamma.8=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Digamma.9", Digamma.value(Double.NaN)); }
        catch (RuntimeException ex) { System.out.println("Digamma.9=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Digamma.10", Digamma.value(Double.POSITIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("Digamma.10=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Digamma.11", Digamma.value(Double.NEGATIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("Digamma.11=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Trigamma.0", Trigamma.value(-2.5)); }
        catch (RuntimeException ex) { System.out.println("Trigamma.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Trigamma.1", Trigamma.value(-0.5)); }
        catch (RuntimeException ex) { System.out.println("Trigamma.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Trigamma.2", Trigamma.value(-0.0)); }
        catch (RuntimeException ex) { System.out.println("Trigamma.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Trigamma.3", Trigamma.value(0.0)); }
        catch (RuntimeException ex) { System.out.println("Trigamma.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Trigamma.4", Trigamma.value(0.25)); }
        catch (RuntimeException ex) { System.out.println("Trigamma.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Trigamma.5", Trigamma.value(0.5)); }
        catch (RuntimeException ex) { System.out.println("Trigamma.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Trigamma.6", Trigamma.value(1.0)); }
        catch (RuntimeException ex) { System.out.println("Trigamma.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Trigamma.7", Trigamma.value(2.0)); }
        catch (RuntimeException ex) { System.out.println("Trigamma.7=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Trigamma.8", Trigamma.value(10.0)); }
        catch (RuntimeException ex) { System.out.println("Trigamma.8=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Trigamma.9", Trigamma.value(Double.NaN)); }
        catch (RuntimeException ex) { System.out.println("Trigamma.9=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Trigamma.10", Trigamma.value(Double.POSITIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("Trigamma.10=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Trigamma.11", Trigamma.value(Double.NEGATIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("Trigamma.11=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erf.0", Erf.value(-2.5)); }
        catch (RuntimeException ex) { System.out.println("Erf.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erf.1", Erf.value(-0.5)); }
        catch (RuntimeException ex) { System.out.println("Erf.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erf.2", Erf.value(-0.0)); }
        catch (RuntimeException ex) { System.out.println("Erf.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erf.3", Erf.value(0.0)); }
        catch (RuntimeException ex) { System.out.println("Erf.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erf.4", Erf.value(0.25)); }
        catch (RuntimeException ex) { System.out.println("Erf.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erf.5", Erf.value(0.5)); }
        catch (RuntimeException ex) { System.out.println("Erf.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erf.6", Erf.value(1.0)); }
        catch (RuntimeException ex) { System.out.println("Erf.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erf.7", Erf.value(2.0)); }
        catch (RuntimeException ex) { System.out.println("Erf.7=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erf.8", Erf.value(10.0)); }
        catch (RuntimeException ex) { System.out.println("Erf.8=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erf.9", Erf.value(Double.NaN)); }
        catch (RuntimeException ex) { System.out.println("Erf.9=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erf.10", Erf.value(Double.POSITIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("Erf.10=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erf.11", Erf.value(Double.NEGATIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("Erf.11=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfc.0", Erfc.value(-2.5)); }
        catch (RuntimeException ex) { System.out.println("Erfc.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfc.1", Erfc.value(-0.5)); }
        catch (RuntimeException ex) { System.out.println("Erfc.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfc.2", Erfc.value(-0.0)); }
        catch (RuntimeException ex) { System.out.println("Erfc.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfc.3", Erfc.value(0.0)); }
        catch (RuntimeException ex) { System.out.println("Erfc.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfc.4", Erfc.value(0.25)); }
        catch (RuntimeException ex) { System.out.println("Erfc.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfc.5", Erfc.value(0.5)); }
        catch (RuntimeException ex) { System.out.println("Erfc.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfc.6", Erfc.value(1.0)); }
        catch (RuntimeException ex) { System.out.println("Erfc.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfc.7", Erfc.value(2.0)); }
        catch (RuntimeException ex) { System.out.println("Erfc.7=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfc.8", Erfc.value(10.0)); }
        catch (RuntimeException ex) { System.out.println("Erfc.8=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfc.9", Erfc.value(Double.NaN)); }
        catch (RuntimeException ex) { System.out.println("Erfc.9=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfc.10", Erfc.value(Double.POSITIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("Erfc.10=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfc.11", Erfc.value(Double.NEGATIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("Erfc.11=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfcx.0", Erfcx.value(-2.5)); }
        catch (RuntimeException ex) { System.out.println("Erfcx.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfcx.1", Erfcx.value(-0.5)); }
        catch (RuntimeException ex) { System.out.println("Erfcx.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfcx.2", Erfcx.value(-0.0)); }
        catch (RuntimeException ex) { System.out.println("Erfcx.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfcx.3", Erfcx.value(0.0)); }
        catch (RuntimeException ex) { System.out.println("Erfcx.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfcx.4", Erfcx.value(0.25)); }
        catch (RuntimeException ex) { System.out.println("Erfcx.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfcx.5", Erfcx.value(0.5)); }
        catch (RuntimeException ex) { System.out.println("Erfcx.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfcx.6", Erfcx.value(1.0)); }
        catch (RuntimeException ex) { System.out.println("Erfcx.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfcx.7", Erfcx.value(2.0)); }
        catch (RuntimeException ex) { System.out.println("Erfcx.7=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfcx.8", Erfcx.value(10.0)); }
        catch (RuntimeException ex) { System.out.println("Erfcx.8=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfcx.9", Erfcx.value(Double.NaN)); }
        catch (RuntimeException ex) { System.out.println("Erfcx.9=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfcx.10", Erfcx.value(Double.POSITIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("Erfcx.10=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Erfcx.11", Erfcx.value(Double.NEGATIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("Erfcx.11=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErf.0", InverseErf.value(-2.5)); }
        catch (RuntimeException ex) { System.out.println("InverseErf.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErf.1", InverseErf.value(-0.5)); }
        catch (RuntimeException ex) { System.out.println("InverseErf.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErf.2", InverseErf.value(-0.0)); }
        catch (RuntimeException ex) { System.out.println("InverseErf.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErf.3", InverseErf.value(0.0)); }
        catch (RuntimeException ex) { System.out.println("InverseErf.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErf.4", InverseErf.value(0.25)); }
        catch (RuntimeException ex) { System.out.println("InverseErf.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErf.5", InverseErf.value(0.5)); }
        catch (RuntimeException ex) { System.out.println("InverseErf.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErf.6", InverseErf.value(1.0)); }
        catch (RuntimeException ex) { System.out.println("InverseErf.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErf.7", InverseErf.value(2.0)); }
        catch (RuntimeException ex) { System.out.println("InverseErf.7=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErf.8", InverseErf.value(10.0)); }
        catch (RuntimeException ex) { System.out.println("InverseErf.8=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErf.9", InverseErf.value(Double.NaN)); }
        catch (RuntimeException ex) { System.out.println("InverseErf.9=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErf.10", InverseErf.value(Double.POSITIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("InverseErf.10=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErf.11", InverseErf.value(Double.NEGATIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("InverseErf.11=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErfc.0", InverseErfc.value(-2.5)); }
        catch (RuntimeException ex) { System.out.println("InverseErfc.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErfc.1", InverseErfc.value(-0.5)); }
        catch (RuntimeException ex) { System.out.println("InverseErfc.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErfc.2", InverseErfc.value(-0.0)); }
        catch (RuntimeException ex) { System.out.println("InverseErfc.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErfc.3", InverseErfc.value(0.0)); }
        catch (RuntimeException ex) { System.out.println("InverseErfc.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErfc.4", InverseErfc.value(0.25)); }
        catch (RuntimeException ex) { System.out.println("InverseErfc.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErfc.5", InverseErfc.value(0.5)); }
        catch (RuntimeException ex) { System.out.println("InverseErfc.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErfc.6", InverseErfc.value(1.0)); }
        catch (RuntimeException ex) { System.out.println("InverseErfc.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErfc.7", InverseErfc.value(2.0)); }
        catch (RuntimeException ex) { System.out.println("InverseErfc.7=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErfc.8", InverseErfc.value(10.0)); }
        catch (RuntimeException ex) { System.out.println("InverseErfc.8=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErfc.9", InverseErfc.value(Double.NaN)); }
        catch (RuntimeException ex) { System.out.println("InverseErfc.9=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErfc.10", InverseErfc.value(Double.POSITIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("InverseErfc.10=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InverseErfc.11", InverseErfc.value(Double.NEGATIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("InverseErfc.11=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma1p.0", LogGamma1p.value(-2.5)); }
        catch (RuntimeException ex) { System.out.println("LogGamma1p.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma1p.1", LogGamma1p.value(-0.5)); }
        catch (RuntimeException ex) { System.out.println("LogGamma1p.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma1p.2", LogGamma1p.value(-0.0)); }
        catch (RuntimeException ex) { System.out.println("LogGamma1p.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma1p.3", LogGamma1p.value(0.0)); }
        catch (RuntimeException ex) { System.out.println("LogGamma1p.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma1p.4", LogGamma1p.value(0.25)); }
        catch (RuntimeException ex) { System.out.println("LogGamma1p.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma1p.5", LogGamma1p.value(0.5)); }
        catch (RuntimeException ex) { System.out.println("LogGamma1p.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma1p.6", LogGamma1p.value(1.0)); }
        catch (RuntimeException ex) { System.out.println("LogGamma1p.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma1p.7", LogGamma1p.value(2.0)); }
        catch (RuntimeException ex) { System.out.println("LogGamma1p.7=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma1p.8", LogGamma1p.value(10.0)); }
        catch (RuntimeException ex) { System.out.println("LogGamma1p.8=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma1p.9", LogGamma1p.value(Double.NaN)); }
        catch (RuntimeException ex) { System.out.println("LogGamma1p.9=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma1p.10", LogGamma1p.value(Double.POSITIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("LogGamma1p.10=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma1p.11", LogGamma1p.value(Double.NEGATIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("LogGamma1p.11=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InvGamma1pm1.0", InvGamma1pm1.value(-2.5)); }
        catch (RuntimeException ex) { System.out.println("InvGamma1pm1.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InvGamma1pm1.1", InvGamma1pm1.value(-0.5)); }
        catch (RuntimeException ex) { System.out.println("InvGamma1pm1.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InvGamma1pm1.2", InvGamma1pm1.value(-0.0)); }
        catch (RuntimeException ex) { System.out.println("InvGamma1pm1.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InvGamma1pm1.3", InvGamma1pm1.value(0.0)); }
        catch (RuntimeException ex) { System.out.println("InvGamma1pm1.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InvGamma1pm1.4", InvGamma1pm1.value(0.25)); }
        catch (RuntimeException ex) { System.out.println("InvGamma1pm1.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InvGamma1pm1.5", InvGamma1pm1.value(0.5)); }
        catch (RuntimeException ex) { System.out.println("InvGamma1pm1.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InvGamma1pm1.6", InvGamma1pm1.value(1.0)); }
        catch (RuntimeException ex) { System.out.println("InvGamma1pm1.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InvGamma1pm1.7", InvGamma1pm1.value(2.0)); }
        catch (RuntimeException ex) { System.out.println("InvGamma1pm1.7=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InvGamma1pm1.8", InvGamma1pm1.value(10.0)); }
        catch (RuntimeException ex) { System.out.println("InvGamma1pm1.8=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InvGamma1pm1.9", InvGamma1pm1.value(Double.NaN)); }
        catch (RuntimeException ex) { System.out.println("InvGamma1pm1.9=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InvGamma1pm1.10", InvGamma1pm1.value(Double.POSITIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("InvGamma1pm1.10=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("InvGamma1pm1.11", InvGamma1pm1.value(Double.NEGATIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("InvGamma1pm1.11=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LanczosApproximation.0", LanczosApproximation.value(-2.5)); }
        catch (RuntimeException ex) { System.out.println("LanczosApproximation.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LanczosApproximation.1", LanczosApproximation.value(-0.5)); }
        catch (RuntimeException ex) { System.out.println("LanczosApproximation.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LanczosApproximation.2", LanczosApproximation.value(-0.0)); }
        catch (RuntimeException ex) { System.out.println("LanczosApproximation.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LanczosApproximation.3", LanczosApproximation.value(0.0)); }
        catch (RuntimeException ex) { System.out.println("LanczosApproximation.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LanczosApproximation.4", LanczosApproximation.value(0.25)); }
        catch (RuntimeException ex) { System.out.println("LanczosApproximation.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LanczosApproximation.5", LanczosApproximation.value(0.5)); }
        catch (RuntimeException ex) { System.out.println("LanczosApproximation.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LanczosApproximation.6", LanczosApproximation.value(1.0)); }
        catch (RuntimeException ex) { System.out.println("LanczosApproximation.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LanczosApproximation.7", LanczosApproximation.value(2.0)); }
        catch (RuntimeException ex) { System.out.println("LanczosApproximation.7=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LanczosApproximation.8", LanczosApproximation.value(10.0)); }
        catch (RuntimeException ex) { System.out.println("LanczosApproximation.8=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LanczosApproximation.9", LanczosApproximation.value(Double.NaN)); }
        catch (RuntimeException ex) { System.out.println("LanczosApproximation.9=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LanczosApproximation.10", LanczosApproximation.value(Double.POSITIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("LanczosApproximation.10=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LanczosApproximation.11", LanczosApproximation.value(Double.NEGATIVE_INFINITY)); }
        catch (RuntimeException ex) { System.out.println("LanczosApproximation.11=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Lanczos.g", LanczosApproximation.g()); }
        catch (RuntimeException ex) { System.out.println("Lanczos.g=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Beta.0", Beta.value(.5, .5)); }
        catch (RuntimeException ex) { System.out.println("Beta.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogBeta.0", LogBeta.value(.5, .5)); }
        catch (RuntimeException ex) { System.out.println("LogBeta.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("GammaRatio.0", GammaRatio.value(.5, .5)); }
        catch (RuntimeException ex) { System.out.println("GammaRatio.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("GammaRatio.delta.0", GammaRatio.delta(.5, .5)); }
        catch (RuntimeException ex) { System.out.println("GammaRatio.delta.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Beta.1", Beta.value(1, 2)); }
        catch (RuntimeException ex) { System.out.println("Beta.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogBeta.1", LogBeta.value(1, 2)); }
        catch (RuntimeException ex) { System.out.println("LogBeta.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("GammaRatio.1", GammaRatio.value(1, 2)); }
        catch (RuntimeException ex) { System.out.println("GammaRatio.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("GammaRatio.delta.1", GammaRatio.delta(1, 2)); }
        catch (RuntimeException ex) { System.out.println("GammaRatio.delta.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Beta.2", Beta.value(2.5, 3.5)); }
        catch (RuntimeException ex) { System.out.println("Beta.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogBeta.2", LogBeta.value(2.5, 3.5)); }
        catch (RuntimeException ex) { System.out.println("LogBeta.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("GammaRatio.2", GammaRatio.value(2.5, 3.5)); }
        catch (RuntimeException ex) { System.out.println("GammaRatio.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("GammaRatio.delta.2", GammaRatio.delta(2.5, 3.5)); }
        catch (RuntimeException ex) { System.out.println("GammaRatio.delta.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Beta.3", Beta.value(20, 30)); }
        catch (RuntimeException ex) { System.out.println("Beta.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogBeta.3", LogBeta.value(20, 30)); }
        catch (RuntimeException ex) { System.out.println("LogBeta.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("GammaRatio.3", GammaRatio.value(20, 30)); }
        catch (RuntimeException ex) { System.out.println("GammaRatio.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("GammaRatio.delta.3", GammaRatio.delta(20, 30)); }
        catch (RuntimeException ex) { System.out.println("GammaRatio.delta.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Lower.0", IncompleteGamma.Lower.value(.5, .25)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Lower.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Lower.policy.0", IncompleteGamma.Lower.value(.5, .25, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Lower.policy.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Upper.0", IncompleteGamma.Upper.value(.5, .25)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Upper.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Upper.policy.0", IncompleteGamma.Upper.value(.5, .25, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Upper.policy.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.0", RegularizedGamma.P.value(.5, .25)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.policy.0", RegularizedGamma.P.value(.5, .25, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.policy.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.0", RegularizedGamma.Q.value(.5, .25)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.policy.0", RegularizedGamma.Q.value(.5, .25, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.policy.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.derivative.0", RegularizedGamma.P.derivative(.5, .25)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.derivative.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.derivative.0", RegularizedGamma.Q.derivative(.5, .25)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.derivative.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Lower.1", IncompleteGamma.Lower.value(1, 1)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Lower.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Lower.policy.1", IncompleteGamma.Lower.value(1, 1, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Lower.policy.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Upper.1", IncompleteGamma.Upper.value(1, 1)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Upper.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Upper.policy.1", IncompleteGamma.Upper.value(1, 1, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Upper.policy.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.1", RegularizedGamma.P.value(1, 1)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.policy.1", RegularizedGamma.P.value(1, 1, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.policy.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.1", RegularizedGamma.Q.value(1, 1)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.policy.1", RegularizedGamma.Q.value(1, 1, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.policy.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.derivative.1", RegularizedGamma.P.derivative(1, 1)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.derivative.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.derivative.1", RegularizedGamma.Q.derivative(1, 1)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.derivative.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Lower.2", IncompleteGamma.Lower.value(2.5, 3)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Lower.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Lower.policy.2", IncompleteGamma.Lower.value(2.5, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Lower.policy.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Upper.2", IncompleteGamma.Upper.value(2.5, 3)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Upper.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Upper.policy.2", IncompleteGamma.Upper.value(2.5, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Upper.policy.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.2", RegularizedGamma.P.value(2.5, 3)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.policy.2", RegularizedGamma.P.value(2.5, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.policy.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.2", RegularizedGamma.Q.value(2.5, 3)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.policy.2", RegularizedGamma.Q.value(2.5, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.policy.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.derivative.2", RegularizedGamma.P.derivative(2.5, 3)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.derivative.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.derivative.2", RegularizedGamma.Q.derivative(2.5, 3)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.derivative.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Lower.3", IncompleteGamma.Lower.value(20, 25)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Lower.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Lower.policy.3", IncompleteGamma.Lower.value(20, 25, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Lower.policy.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Upper.3", IncompleteGamma.Upper.value(20, 25)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Upper.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Upper.policy.3", IncompleteGamma.Upper.value(20, 25, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Upper.policy.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.3", RegularizedGamma.P.value(20, 25)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.policy.3", RegularizedGamma.P.value(20, 25, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.policy.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.3", RegularizedGamma.Q.value(20, 25)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.policy.3", RegularizedGamma.Q.value(20, 25, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.policy.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.derivative.3", RegularizedGamma.P.derivative(20, 25)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.derivative.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.derivative.3", RegularizedGamma.Q.derivative(20, 25)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.derivative.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Lower.4", IncompleteGamma.Lower.value(3, 0)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Lower.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Lower.policy.4", IncompleteGamma.Lower.value(3, 0, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Lower.policy.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Upper.4", IncompleteGamma.Upper.value(3, 0)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Upper.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Upper.policy.4", IncompleteGamma.Upper.value(3, 0, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Upper.policy.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.4", RegularizedGamma.P.value(3, 0)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.policy.4", RegularizedGamma.P.value(3, 0, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.policy.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.4", RegularizedGamma.Q.value(3, 0)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.policy.4", RegularizedGamma.Q.value(3, 0, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.policy.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.derivative.4", RegularizedGamma.P.derivative(3, 0)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.derivative.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.derivative.4", RegularizedGamma.Q.derivative(3, 0)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.derivative.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Lower.5", IncompleteGamma.Lower.value(-1, 1)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Lower.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Lower.policy.5", IncompleteGamma.Lower.value(-1, 1, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Lower.policy.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Upper.5", IncompleteGamma.Upper.value(-1, 1)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Upper.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Upper.policy.5", IncompleteGamma.Upper.value(-1, 1, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Upper.policy.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.5", RegularizedGamma.P.value(-1, 1)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.policy.5", RegularizedGamma.P.value(-1, 1, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.policy.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.5", RegularizedGamma.Q.value(-1, 1)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.policy.5", RegularizedGamma.Q.value(-1, 1, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.policy.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.derivative.5", RegularizedGamma.P.derivative(-1, 1)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.derivative.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.derivative.5", RegularizedGamma.Q.derivative(-1, 1)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.derivative.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Lower.6", IncompleteGamma.Lower.value(2, -1)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Lower.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Lower.policy.6", IncompleteGamma.Lower.value(2, -1, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Lower.policy.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Upper.6", IncompleteGamma.Upper.value(2, -1)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Upper.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteGamma.Upper.policy.6", IncompleteGamma.Upper.value(2, -1, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteGamma.Upper.policy.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.6", RegularizedGamma.P.value(2, -1)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.policy.6", RegularizedGamma.P.value(2, -1, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.policy.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.6", RegularizedGamma.Q.value(2, -1)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.policy.6", RegularizedGamma.Q.value(2, -1, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.policy.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.P.derivative.6", RegularizedGamma.P.derivative(2, -1)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.P.derivative.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedGamma.Q.derivative.6", RegularizedGamma.Q.derivative(2, -1)); }
        catch (RuntimeException ex) { System.out.println("RegularizedGamma.Q.derivative.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.0", IncompleteBeta.value(0, .5, .5)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.policy.0", IncompleteBeta.value(0, .5, .5, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.policy.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.complement.0", IncompleteBeta.complement(0, .5, .5)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.complement.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.complement.policy.0", IncompleteBeta.complement(0, .5, .5, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.complement.policy.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.0", RegularizedBeta.value(0, .5, .5)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.policy.0", RegularizedBeta.value(0, .5, .5, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.policy.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.complement.0", RegularizedBeta.complement(0, .5, .5)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.complement.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.complement.policy.0", RegularizedBeta.complement(0, .5, .5, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.complement.policy.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.derivative.0", RegularizedBeta.derivative(0, .5, .5)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.derivative.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.1", IncompleteBeta.value(.25, 2, 3)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.policy.1", IncompleteBeta.value(.25, 2, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.policy.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.complement.1", IncompleteBeta.complement(.25, 2, 3)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.complement.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.complement.policy.1", IncompleteBeta.complement(.25, 2, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.complement.policy.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.1", RegularizedBeta.value(.25, 2, 3)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.policy.1", RegularizedBeta.value(.25, 2, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.policy.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.complement.1", RegularizedBeta.complement(.25, 2, 3)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.complement.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.complement.policy.1", RegularizedBeta.complement(.25, 2, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.complement.policy.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.derivative.1", RegularizedBeta.derivative(.25, 2, 3)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.derivative.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.2", IncompleteBeta.value(.5, .5, .5)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.policy.2", IncompleteBeta.value(.5, .5, .5, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.policy.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.complement.2", IncompleteBeta.complement(.5, .5, .5)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.complement.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.complement.policy.2", IncompleteBeta.complement(.5, .5, .5, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.complement.policy.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.2", RegularizedBeta.value(.5, .5, .5)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.policy.2", RegularizedBeta.value(.5, .5, .5, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.policy.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.complement.2", RegularizedBeta.complement(.5, .5, .5)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.complement.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.complement.policy.2", RegularizedBeta.complement(.5, .5, .5, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.complement.policy.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.derivative.2", RegularizedBeta.derivative(.5, .5, .5)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.derivative.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.3", IncompleteBeta.value(.7, 20, 30)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.policy.3", IncompleteBeta.value(.7, 20, 30, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.policy.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.complement.3", IncompleteBeta.complement(.7, 20, 30)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.complement.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.complement.policy.3", IncompleteBeta.complement(.7, 20, 30, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.complement.policy.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.3", RegularizedBeta.value(.7, 20, 30)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.policy.3", RegularizedBeta.value(.7, 20, 30, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.policy.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.complement.3", RegularizedBeta.complement(.7, 20, 30)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.complement.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.complement.policy.3", RegularizedBeta.complement(.7, 20, 30, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.complement.policy.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.derivative.3", RegularizedBeta.derivative(.7, 20, 30)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.derivative.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.4", IncompleteBeta.value(1, 2, 4)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.policy.4", IncompleteBeta.value(1, 2, 4, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.policy.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.complement.4", IncompleteBeta.complement(1, 2, 4)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.complement.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.complement.policy.4", IncompleteBeta.complement(1, 2, 4, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.complement.policy.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.4", RegularizedBeta.value(1, 2, 4)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.policy.4", RegularizedBeta.value(1, 2, 4, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.policy.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.complement.4", RegularizedBeta.complement(1, 2, 4)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.complement.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.complement.policy.4", RegularizedBeta.complement(1, 2, 4, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.complement.policy.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.derivative.4", RegularizedBeta.derivative(1, 2, 4)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.derivative.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.5", IncompleteBeta.value(-.1, 2, 3)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.policy.5", IncompleteBeta.value(-.1, 2, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.policy.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.complement.5", IncompleteBeta.complement(-.1, 2, 3)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.complement.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.complement.policy.5", IncompleteBeta.complement(-.1, 2, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.complement.policy.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.5", RegularizedBeta.value(-.1, 2, 3)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.policy.5", RegularizedBeta.value(-.1, 2, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.policy.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.complement.5", RegularizedBeta.complement(-.1, 2, 3)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.complement.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.complement.policy.5", RegularizedBeta.complement(-.1, 2, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.complement.policy.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.derivative.5", RegularizedBeta.derivative(-.1, 2, 3)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.derivative.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.6", IncompleteBeta.value(.5, -1, 3)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.policy.6", IncompleteBeta.value(.5, -1, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.policy.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.complement.6", IncompleteBeta.complement(.5, -1, 3)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.complement.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("IncompleteBeta.complement.policy.6", IncompleteBeta.complement(.5, -1, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("IncompleteBeta.complement.policy.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.6", RegularizedBeta.value(.5, -1, 3)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.policy.6", RegularizedBeta.value(.5, -1, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.policy.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.complement.6", RegularizedBeta.complement(.5, -1, 3)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.complement.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.complement.policy.6", RegularizedBeta.complement(.5, -1, 3, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.complement.policy.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("RegularizedBeta.derivative.6", RegularizedBeta.derivative(.5, -1, 3)); }
        catch (RuntimeException ex) { System.out.println("RegularizedBeta.derivative.6=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("ErfDifference.0", ErfDifference.value(-1, 1)); }
        catch (RuntimeException ex) { System.out.println("ErfDifference.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("ErfDifference.1", ErfDifference.value(1, -1)); }
        catch (RuntimeException ex) { System.out.println("ErfDifference.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("ErfDifference.2", ErfDifference.value(1, 1)); }
        catch (RuntimeException ex) { System.out.println("ErfDifference.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("ErfDifference.3", ErfDifference.value(2, 3)); }
        catch (RuntimeException ex) { System.out.println("ErfDifference.3=ERROR:" + ex.getClass().getSimpleName()); }
        int[] sign0 = {17, 19};
        try { out("LogGamma.sign.0", LogGamma.value(-2.5, sign0)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.sign.0=ERROR:" + ex.getClass().getSimpleName()); }
        System.out.println("LogGamma.sign-state.0=" + sign0[0] + ":" + sign0[1]);
        try { out("LogGamma.empty-sign.0", LogGamma.value(-2.5, new int[0])); }
        catch (RuntimeException ex) { System.out.println("LogGamma.empty-sign.0=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.null-sign.0", LogGamma.value(-2.5, null)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.null-sign.0=ERROR:" + ex.getClass().getSimpleName()); }
        int[] sign1 = {17, 19};
        try { out("LogGamma.sign.1", LogGamma.value(-.5, sign1)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.sign.1=ERROR:" + ex.getClass().getSimpleName()); }
        System.out.println("LogGamma.sign-state.1=" + sign1[0] + ":" + sign1[1]);
        try { out("LogGamma.empty-sign.1", LogGamma.value(-.5, new int[0])); }
        catch (RuntimeException ex) { System.out.println("LogGamma.empty-sign.1=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.null-sign.1", LogGamma.value(-.5, null)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.null-sign.1=ERROR:" + ex.getClass().getSimpleName()); }
        int[] sign2 = {17, 19};
        try { out("LogGamma.sign.2", LogGamma.value(0, sign2)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.sign.2=ERROR:" + ex.getClass().getSimpleName()); }
        System.out.println("LogGamma.sign-state.2=" + sign2[0] + ":" + sign2[1]);
        try { out("LogGamma.empty-sign.2", LogGamma.value(0, new int[0])); }
        catch (RuntimeException ex) { System.out.println("LogGamma.empty-sign.2=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.null-sign.2", LogGamma.value(0, null)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.null-sign.2=ERROR:" + ex.getClass().getSimpleName()); }
        int[] sign3 = {17, 19};
        try { out("LogGamma.sign.3", LogGamma.value(.5, sign3)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.sign.3=ERROR:" + ex.getClass().getSimpleName()); }
        System.out.println("LogGamma.sign-state.3=" + sign3[0] + ":" + sign3[1]);
        try { out("LogGamma.empty-sign.3", LogGamma.value(.5, new int[0])); }
        catch (RuntimeException ex) { System.out.println("LogGamma.empty-sign.3=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.null-sign.3", LogGamma.value(.5, null)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.null-sign.3=ERROR:" + ex.getClass().getSimpleName()); }
        int[] sign4 = {17, 19};
        try { out("LogGamma.sign.4", LogGamma.value(2, sign4)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.sign.4=ERROR:" + ex.getClass().getSimpleName()); }
        System.out.println("LogGamma.sign-state.4=" + sign4[0] + ":" + sign4[1]);
        try { out("LogGamma.empty-sign.4", LogGamma.value(2, new int[0])); }
        catch (RuntimeException ex) { System.out.println("LogGamma.empty-sign.4=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.null-sign.4", LogGamma.value(2, null)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.null-sign.4=ERROR:" + ex.getClass().getSimpleName()); }
        int[] sign5 = {17, 19};
        try { out("LogGamma.sign.5", LogGamma.value(Double.NaN, sign5)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.sign.5=ERROR:" + ex.getClass().getSimpleName()); }
        System.out.println("LogGamma.sign-state.5=" + sign5[0] + ":" + sign5[1]);
        try { out("LogGamma.empty-sign.5", LogGamma.value(Double.NaN, new int[0])); }
        catch (RuntimeException ex) { System.out.println("LogGamma.empty-sign.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("LogGamma.null-sign.5", LogGamma.value(Double.NaN, null)); }
        catch (RuntimeException ex) { System.out.println("LogGamma.null-sign.5=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Beta.classic.0.true", BoostBeta.ibetaFraction(2, 3, .25, 1 - .25, Policy.getDefault(), true)); }
        catch (RuntimeException ex) { System.out.println("Beta.classic.0.true=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Beta.classic.0.false", BoostBeta.ibetaFraction(2, 3, .25, 1 - .25, Policy.getDefault(), false)); }
        catch (RuntimeException ex) { System.out.println("Beta.classic.0.false=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Beta.classic.1.true", BoostBeta.ibetaFraction(3.5, 2, .4, 1 - .4, Policy.getDefault(), true)); }
        catch (RuntimeException ex) { System.out.println("Beta.classic.1.true=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Beta.classic.1.false", BoostBeta.ibetaFraction(3.5, 2, .4, 1 - .4, Policy.getDefault(), false)); }
        catch (RuntimeException ex) { System.out.println("Beta.classic.1.false=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Gamma.policy-failure", RegularizedGamma.P.value(20, 10, 1e-14, 1)); }
        catch (RuntimeException ex) { System.out.println("Gamma.policy-failure=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Gamma.upper-policy-failure", IncompleteGamma.Upper.value(20, 10, 1e-14, 1)); }
        catch (RuntimeException ex) { System.out.println("Gamma.upper-policy-failure=ERROR:" + ex.getClass().getSimpleName()); }
        // These historical labels exercise a low-limit finite path, not nonconvergence.
        try { out("Beta.policy-failure", RegularizedBeta.value(.4, 20, 30, 1e-14, 1)); }
        catch (RuntimeException ex) { System.out.println("Beta.policy-failure=ERROR:" + ex.getClass().getSimpleName()); }
        try { out("Beta.complement-policy-failure", IncompleteBeta.complement(.4, 20, 30, 1e-14, 1)); }
        catch (RuntimeException ex) { System.out.println("Beta.complement-policy-failure=ERROR:" + ex.getClass().getSimpleName()); }
        System.out.println("Policy.singleton=" + (Policy.getDefault() == Policy.getDefault()));
        out("Policy.epsilon", Policy.getDefault().getEps());
        System.out.println("Policy.max=" + Policy.getDefault().getMaxIterations());

        // Ordinary noninteger series path: actual JVM nonconvergence plus same-input controls.
        // Preserve exception class/message and the same exact-bit finite-value policy.
        try { out("Beta.series-policy.regularized.limit1", RegularizedBeta.value(.1, .5, .7, 1e-14, 1)); }
        catch (RuntimeException ex) { System.out.println("Beta.series-policy.regularized.limit1=ERROR:" + ex.getClass().getName() + ":" + ex.getMessage()); }
        try { out("Beta.series-policy.regularized-complement.limit1", RegularizedBeta.complement(.1, .5, .7, 1e-14, 1)); }
        catch (RuntimeException ex) { System.out.println("Beta.series-policy.regularized-complement.limit1=ERROR:" + ex.getClass().getName() + ":" + ex.getMessage()); }
        try { out("Beta.series-policy.incomplete.limit1", IncompleteBeta.value(.1, .5, .7, 1e-14, 1)); }
        catch (RuntimeException ex) { System.out.println("Beta.series-policy.incomplete.limit1=ERROR:" + ex.getClass().getName() + ":" + ex.getMessage()); }
        try { out("Beta.series-policy.incomplete-complement.limit1", IncompleteBeta.complement(.1, .5, .7, 1e-14, 1)); }
        catch (RuntimeException ex) { System.out.println("Beta.series-policy.incomplete-complement.limit1=ERROR:" + ex.getClass().getName() + ":" + ex.getMessage()); }
        try { out("Beta.series-policy.regularized.converged", RegularizedBeta.value(.1, .5, .7, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("Beta.series-policy.regularized.converged=ERROR:" + ex.getClass().getName() + ":" + ex.getMessage()); }
        try { out("Beta.series-policy.regularized-complement.converged", RegularizedBeta.complement(.1, .5, .7, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("Beta.series-policy.regularized-complement.converged=ERROR:" + ex.getClass().getName() + ":" + ex.getMessage()); }
        try { out("Beta.series-policy.incomplete.converged", IncompleteBeta.value(.1, .5, .7, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("Beta.series-policy.incomplete.converged=ERROR:" + ex.getClass().getName() + ":" + ex.getMessage()); }
        try { out("Beta.series-policy.incomplete-complement.converged", IncompleteBeta.complement(.1, .5, .7, 1e-14, 10000)); }
        catch (RuntimeException ex) { System.out.println("Beta.series-policy.incomplete-complement.converged=ERROR:" + ex.getClass().getName() + ":" + ex.getMessage()); }

        continuedFractionSqrt();
        continuedFractionGolden();
    }

    // Independent ordinary continued fractions retain callback state through the abstract API.
    static final class ContinuedFractionSqrt2CF extends org.apache.commons.numbers.fraction.ContinuedFraction {
        int aCalls, bCalls, lastA, lastB;
        protected double getA(int n, double x) { aCalls++; lastA = n; return 1; }
        protected double getB(int n, double x) { bCalls++; lastB = n; return n == 0 ? 1 : x; }
    }
    static final class ContinuedFractionGoldenCF extends org.apache.commons.numbers.fraction.ContinuedFraction {
        int aCalls, bCalls, lastA, lastB;
        protected double getA(int n, double x) { aCalls++; lastA = n; return x; }
        protected double getB(int n, double x) { bCalls++; lastB = n; return 1; }
    }
    static void continuedFractionEvaluate(String label, org.apache.commons.numbers.fraction.ContinuedFraction fraction, double x, int limit, boolean defaults) {
        try {
            double value = defaults ? fraction.evaluate(x, 1e-14) : fraction.evaluate(x, 1e-14, limit);
            System.out.println(label + "=" + Double.doubleToLongBits(value));
        } catch (ArithmeticException ex) {
            System.out.println(label + "=ERROR:" + ex.getClass().getName() + ":" + ex.getMessage());
        }
    }
    static void continuedFractionSqrt() {
        ContinuedFractionSqrt2CF value = new ContinuedFractionSqrt2CF();
        org.apache.commons.numbers.fraction.ContinuedFraction alias = value;
        continuedFractionEvaluate("ContinuedFraction.sqrt2.default", alias, 2, 0, true);
        System.out.println("ContinuedFraction.sqrt2.default.state=" + value.aCalls + ":" + value.bCalls + ":" + value.lastA + ":" + value.lastB);
        continuedFractionEvaluate("ContinuedFraction.sqrt2.explicit", alias, 2, 10000, false);
        System.out.println("ContinuedFraction.sqrt2.explicit.state=" + value.aCalls + ":" + value.bCalls + ":" + value.lastA + ":" + value.lastB);
        continuedFractionEvaluate("ContinuedFraction.sqrt2.repeat", alias, 2, 0, true);
        System.out.println("ContinuedFraction.sqrt2.repeat.state=" + value.aCalls + ":" + value.bCalls + ":" + value.lastA + ":" + value.lastB);
        continuedFractionEvaluate("ContinuedFraction.sqrt2.limit1", alias, 2, 1, false);
        System.out.println("ContinuedFraction.sqrt2.limit1.state=" + value.aCalls + ":" + value.bCalls + ":" + value.lastA + ":" + value.lastB);
        continuedFractionEvaluate("ContinuedFraction.sqrt2.limit0", alias, 2, 0, false);
        System.out.println("ContinuedFraction.sqrt2.limit0.state=" + value.aCalls + ":" + value.bCalls + ":" + value.lastA + ":" + value.lastB);
    }
    static void continuedFractionGolden() {
        ContinuedFractionGoldenCF value = new ContinuedFractionGoldenCF();
        org.apache.commons.numbers.fraction.ContinuedFraction alias = value;
        continuedFractionEvaluate("ContinuedFraction.golden.default", alias, 1, 0, true);
        System.out.println("ContinuedFraction.golden.default.state=" + value.aCalls + ":" + value.bCalls + ":" + value.lastA + ":" + value.lastB);
        continuedFractionEvaluate("ContinuedFraction.golden.explicit", alias, 1, 10000, false);
        System.out.println("ContinuedFraction.golden.explicit.state=" + value.aCalls + ":" + value.bCalls + ":" + value.lastA + ":" + value.lastB);
        continuedFractionEvaluate("ContinuedFraction.golden.repeat", alias, 1, 0, true);
        System.out.println("ContinuedFraction.golden.repeat.state=" + value.aCalls + ":" + value.bCalls + ":" + value.lastA + ":" + value.lastB);
        continuedFractionEvaluate("ContinuedFraction.golden.limit1", alias, 1, 1, false);
        System.out.println("ContinuedFraction.golden.limit1.state=" + value.aCalls + ":" + value.bCalls + ":" + value.lastA + ":" + value.lastB);
        continuedFractionEvaluate("ContinuedFraction.golden.limit0", alias, 1, 0, false);
        System.out.println("ContinuedFraction.golden.limit0.state=" + value.aCalls + ":" + value.bCalls + ":" + value.lastA + ":" + value.lastB);
    }
}
