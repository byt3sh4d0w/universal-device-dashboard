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
        equal(0, ChartScale.inspectionWindows(29_999).length);
        equal(30_000, ChartScale.inspectionWindows(30_000)[0]);
        equal(2, ChartScale.inspectionWindows(299_999).length);
        equal(3, ChartScale.inspectionWindows(899_999).length);
        equal(900_000, ChartScale.inspectionWindows(900_000)[3]);

        equal(75_000, ChartScale.panRightEdge(90_000, -15_000, 30_000, 0, 90_000));
        equal(30_000, ChartScale.panRightEdge(40_000, -15_000, 30_000, 0, 90_000));
        equal(90_000, ChartScale.panRightEdge(80_000, 15_000, 30_000, 0, 90_000));
        equal(12_000, ChartScale.panRightEdge(12_000, -15_000, 30_000, 0, 12_000));

        long[] timestamps = {1_000, 3_000, 24_000, 26_000};
        equal(1, ChartScale.sampleBoundary(timestamps.length, index -> timestamps[index], 3_000, false));
        equal(2, ChartScale.sampleBoundary(timestamps.length, index -> timestamps[index], 3_000, true));
        equal(2, ChartScale.sampleBoundary(timestamps.length, index -> timestamps[index], 12_000, true));
        equal(0, ChartScale.sampleBoundary(0, index -> timestamps[index], 12_000, true));
        equal(-1, ChartScale.nearestSample(timestamps.length, index -> timestamps[index], 12_000, 15_000));
        equal(2, ChartScale.nearestSample(timestamps.length, index -> timestamps[index], 23_000, 3_000));
        System.out.println("Chart scale and viewport: 31 checks passed");
    }

    private static void equal(long expected, long actual) {
        if (expected != actual) throw new AssertionError("Expected " + expected + ", got " + actual);
    }

    private static void near(double expected, double actual) {
        if (Math.abs(expected - actual) > 1e-12) throw new AssertionError("Expected " + expected + ", got " + actual);
    }
}
