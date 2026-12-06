package io.universaldevicedashboard.viewer;

import java.util.function.IntToLongFunction;

final class ChartScale {
    private static final long WINDOW_STEP_MS = 15_000;
    static final long MAX_WINDOW_MS = 60_000;
    static final long MAX_HISTORY_MS = 900_000;
    static final long GAP_MS = 6_000;
    // Keep one polling interval past the longest range even when arrival times jitter.
    static final long HISTORY_RETENTION_MS = MAX_HISTORY_MS + GAP_MS;
    static final int MAX_POINTS = 512;
    private static final long[] INSPECTION_WINDOWS_MS = {30_000, 60_000, 300_000, MAX_HISTORY_MS};
    private static final int[] PERCENT_CEILINGS = {5, 10, 25, 50, 100};

    private ChartScale() {}

    static long windowMs(long historyMs) {
        long bounded = Math.max(1, Math.min(MAX_WINDOW_MS, historyMs));
        return ((bounded - 1) / WINDOW_STEP_MS + 1) * WINDOW_STEP_MS;
    }

    static long[] inspectionWindows(long historyMs) {
        int available = 0;
        while (available < INSPECTION_WINDOWS_MS.length && INSPECTION_WINDOWS_MS[available] <= historyMs) {
            available++;
        }
        return java.util.Arrays.copyOf(INSPECTION_WINDOWS_MS, available);
    }

    static long panRightEdge(long current, long delta, long window, long oldest, long newest) {
        long earliest = oldest + Math.min(window, newest - oldest);
        return Math.max(earliest, Math.min(newest, current + delta));
    }

    static int sampleBoundary(int count, IntToLongFunction timestamp, long edge, boolean afterEqual) {
        int low = 0;
        int high = count;
        while (low < high) {
            int middle = low + (high - low) / 2;
            long value = timestamp.applyAsLong(middle);
            if (value < edge || (afterEqual && value == edge)) low = middle + 1;
            else high = middle;
        }
        return low;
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
