package io.universaldevicedashboard.viewer;

public final class ChartScaleTest {
    public static void main(String[] args) {
        equal(15_000, ChartScale.windowMs(0));
        equal(15_000, ChartScale.windowMs(15_000));
        equal(30_000, ChartScale.windowMs(15_001));
        equal(45_000, ChartScale.windowMs(30_001));
        equal(60_000, ChartScale.windowMs(45_001));
        equal(60_000, ChartScale.windowMs(90_000));
        equal(5, ChartScale.percentCeiling(0));
        equal(5, ChartScale.percentCeiling(2.4));
        equal(10, ChartScale.percentCeiling(5));
        equal(25, ChartScale.percentCeiling(20));
        equal(50, ChartScale.percentCeiling(41));
        equal(100, ChartScale.percentCeiling(85));
        equal(100, ChartScale.percentCeiling(100));
        near(0.001, ChartScale.rateCeiling(0));
        near(0.005, ChartScale.rateCeiling(0.003));
        near(100, ChartScale.rateCeiling(50));
        System.out.println("Chart scale: 16 checks passed");
    }

    private static void equal(long expected, long actual) {
        if (expected != actual) throw new AssertionError("Expected " + expected + ", got " + actual);
    }

    private static void near(double expected, double actual) {
        if (Math.abs(expected - actual) > 1e-12) throw new AssertionError("Expected " + expected + ", got " + actual);
    }
}
