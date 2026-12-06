package io.universaldevicedashboard.viewer;

import java.util.function.IntToLongFunction;

final class ChartScale {
    private static final long WINDOW_STEP_MS = 15_000;
    static final long MAX_WINDOW_MS = 60_000;
    static final long GAP_MS = 6_000;
    private static final int[] PERCENT_CEILINGS = {5, 10, 25, 50, 100};

    private ChartScale() {}

    static long windowMs(long historyMs) {
        long bounded = Math.max(1, Math.min(MAX_WINDOW_MS, historyMs));
        return ((bounded - 1) / WINDOW_STEP_MS + 1) * WINDOW_STEP_MS;
    }

    static int percentCeiling(double peak) {
        double target = peak * 1.15;
        for (int ceiling : PERCENT_CEILINGS) {
            if (ceiling >= target) return ceiling;
        }
        return 100;
    }

    static double rateCeiling(double peak) {
        double target = Math.max(0.001, peak * 1.10);
        double magnitude = Math.pow(10, Math.floor(Math.log10(target)));
        for (int step : new int[]{1, 2, 5}) {
            if (magnitude * step >= target) return magnitude * step;
        }
        return magnitude * 10;
    }

    static int nearestSample(int count, IntToLongFunction sampleTime, long target, long touchRadiusMs) {
        // Leave the middle of gaps longer than the line's connection threshold empty.
        long nearestDistance = Math.min(GAP_MS / 2, touchRadiusMs);
        int nearest = -1;
        for (int index = 0; index < count; index++) {
            long distance = Math.abs(sampleTime.applyAsLong(index) - target);
            if (distance <= nearestDistance) {
                nearest = index;
                nearestDistance = distance;
            }
        }
        return nearest;
    }

    static float tooltipLeft(float pointer, float width, float left, float right, float spacing) {
        if (pointer + spacing + width <= right) return pointer + spacing;
        return Math.max(left, pointer - spacing - width);
    }
}
