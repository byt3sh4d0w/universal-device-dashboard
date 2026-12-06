package io.universaldevicedashboard.viewer;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Rect;
import android.graphics.RectF;
import android.os.Bundle;
import android.text.TextPaint;
import android.text.TextUtils;
import android.util.TypedValue;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewConfiguration;
import android.view.ViewParent;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;

import java.text.DateFormat;
import java.text.DecimalFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.Locale;
import java.util.function.IntToLongFunction;

final class PerformanceChart extends View {
    private static final int MAX_POINTS = 60;
    private static final int GRID = Color.rgb(72, 64, 92);
    private static final int MUTED = Color.rgb(184, 174, 205);
    private static final int TOOLTIP = Color.rgb(40, 38, 58);
    private static final int TEXT = Color.rgb(240, 237, 246);
    private static final int ACTION_PREVIOUS_SAMPLE = View.generateViewId();
    private static final int ACTION_NEXT_SAMPLE = View.generateViewId();

    private final ArrayList<Point> points = new ArrayList<>();
    private final IntToLongFunction sampleTime = index -> points.get(index).time;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final TextPaint textPaint = new TextPaint(Paint.ANTI_ALIAS_FLAG);
    private final Path line = new Path();
    private final Path fill = new Path();
    private final RectF plot = new RectF();
    private final DateFormat timeFormat = DateFormat.getTimeInstance(DateFormat.MEDIUM);
    private final DecimalFormat numberFormat = new DecimalFormat("0.####");
    private final int accent;
    private final String title;
    private final boolean adaptiveScale;
    private final String unit;
    private final int touchSlop;
    private long windowMs = ChartScale.windowMs(0);
    private double floor;
    private double ceiling;
    private boolean hasReadings;
    private int selection = -1;
    private String selectedValue;
    private String selectedTime;
    private float downX;
    private float downY;
    private boolean scrubbing;

    private static final class Point {
        final long time;
        final Double value;

        Point(long time, Double value) {
            this.time = time;
            this.value = value;
        }
    }

    PerformanceChart(Context context, String title, int accent, boolean adaptiveScale) {
        this(context, title, accent, adaptiveScale, "%");
    }

    PerformanceChart(Context context, String title, int accent, String unit) {
        this(context, title, accent, false, unit);
    }

    private PerformanceChart(Context context, String title, int accent, boolean adaptiveScale, String unit) {
        super(context);
        this.title = title;
        this.accent = accent;
        this.adaptiveScale = adaptiveScale;
        this.unit = unit;
        ceiling = adaptiveScale ? ChartScale.percentCeiling(0) : 100;
        touchSlop = ViewConfiguration.get(context).getScaledTouchSlop();
        setFocusable(true);
        refreshDescription();
    }

    void append(long time, Double value) {
        if (!points.isEmpty() && time < points.get(points.size() - 1).time) {
            points.clear();
            selection = -1;
        }
        points.add(new Point(time, value));
        while (points.size() > MAX_POINTS || time - points.get(0).time > ChartScale.MAX_WINDOW_MS) {
            points.remove(0);
            if (selection >= 0) selection--;
        }
        windowMs = ChartScale.windowMs(time - points.get(0).time);
        double peak = -Double.MAX_VALUE;
        double minimum = Double.MAX_VALUE;
        hasReadings = false;
        for (Point point : points) {
            if (point.value == null) continue;
            hasReadings = true;
            peak = Math.max(peak, point.value);
            minimum = Math.min(minimum, point.value);
        }
        if (hasReadings) {
            if (adaptiveScale) ceiling = ChartScale.percentCeiling(peak);
            else if ("°C".equals(unit)) {
                floor = Math.floor(minimum / 10) * 10 - 10;
                ceiling = Math.ceil(peak / 10) * 10 + 10;
            } else if (!"%".equals(unit)) {
                ceiling = ChartScale.rateCeiling(peak);
            }
        }
        setClickable(true);
        refreshDescription();
        invalidate();
    }

    void clear() {
        points.clear();
        hasReadings = false;
        selection = -1;
        windowMs = ChartScale.windowMs(0);
        ceiling = adaptiveScale ? ChartScale.percentCeiling(0) : 100;
        floor = 0;
        setClickable(false);
        refreshDescription();
        invalidate();
    }

    @Override protected void onSizeChanged(int width, int height, int oldWidth, int oldHeight) {
        super.onSizeChanged(width, height, oldWidth, oldHeight);
        textPaint.setTextSize(sp(10));
        plot.set(textPaint.measureText("%".equals(unit) ? "100%" : "00000") + dp(8), dp(5) - textPaint.ascent() / 2,
                width - dp(6), height - dp(7) + textPaint.ascent());
    }

    @Override protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        if (plot.isEmpty()) return;
        float left = plot.left;
        float right = plot.right;
        float top = plot.top;
        float bottom = plot.bottom;
        drawGrid(canvas, left, right, top, bottom);
        if (hasReadings || selection >= 0) {
            long newest = points.get(points.size() - 1).time;
            if (hasReadings) {
                canvas.save();
                canvas.clipRect(plot);
                drawSeries(canvas, newest, left, right, top, bottom);
                canvas.restore();
            }
            if (selection >= 0) drawSelection(canvas, points.get(selection), newest, left, right, top, bottom);
        } else {
            String message = points.isEmpty() ? "Waiting for samples" : "No readings available";
            String visible = TextUtils.ellipsize(message, textPaint, plot.width(), TextUtils.TruncateAt.END).toString();
            float baseline = plot.centerY() - (textPaint.ascent() + textPaint.descent()) / 2;
            canvas.drawText(visible, plot.centerX() - textPaint.measureText(visible) / 2, baseline, textPaint);
        }
        if (isFocused()) {
            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeWidth(dp(1));
            paint.setColor(MUTED);
            canvas.drawRect(plot, paint);
            paint.setStyle(Paint.Style.FILL);
        }
    }

    private void drawGrid(Canvas canvas, float left, float right, float top, float bottom) {
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(Color.rgb(27, 28, 44));
        canvas.drawRect(left, top, right, bottom, paint);
        paint.setStrokeWidth(dp(1));
        paint.setColor(GRID);
        for (int column = 0; column <= 6; column++) {
            float position = left + (right - left) * column / 6f;
            canvas.drawLine(position, top, position, bottom, paint);
        }
        for (int row = 0; row <= 4; row++) {
            float position = top + (bottom - top) * row / 4f;
            canvas.drawLine(left, position, right, position, paint);
        }
        textPaint.setColor(MUTED);
        textPaint.setTextSize(sp(10));
        float baselineOffset = -(textPaint.ascent() + textPaint.descent()) / 2;
        String maximum = axisLabel(ceiling);
        String minimum = axisLabel(floor);
        canvas.drawText(maximum, left - dp(5) - textPaint.measureText(maximum), top + baselineOffset, textPaint);
        canvas.drawText(minimum, left - dp(5) - textPaint.measureText(minimum), bottom + baselineOffset, textPaint);
        canvas.drawText("−" + windowMs / 1000 + "s", left, getHeight() - dp(5), textPaint);
        canvas.drawText("Latest", right - textPaint.measureText("Latest"), getHeight() - dp(5), textPaint);
    }

    private void drawSeries(Canvas canvas, long newest, float left, float right, float top, float bottom) {
        line.rewind();
        fill.rewind();
        Point previous = null;
        float lastX = 0;
        for (Point point : points) {
            if (previous != null && !joins(previous, point)) {
                fill.lineTo(lastX, bottom);
                fill.close();
                previous = null;
            }
            if (point.value == null) continue;
            float x = x(point.time, newest, left, right);
            float y = y(point.value, top, bottom);
            if (previous == null) {
                line.moveTo(x, y);
                fill.moveTo(x, bottom);
            } else {
                line.lineTo(x, y);
            }
            fill.lineTo(x, y);
            previous = point;
            lastX = x;
        }
        if (previous != null) {
            fill.lineTo(lastX, bottom);
            fill.close();
        }
        paint.setColor(accent);
        paint.setAlpha(65);
        canvas.drawPath(fill, paint);
        paint.setAlpha(255);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(dp(2));
        canvas.drawPath(line, paint);
        paint.setStyle(Paint.Style.FILL);
        // An isolated valid sample has no line segment or fill area.
        for (int index = 0; index < points.size(); index++) {
            Point point = points.get(index);
            if (point.value == null) continue;
            boolean hasBefore = index > 0 && joins(points.get(index - 1), point);
            boolean hasAfter = index < points.size() - 1 && joins(point, points.get(index + 1));
            if ((!hasBefore && !hasAfter) || index == points.size() - 1) {
                canvas.drawCircle(x(point.time, newest, left, right), y(point.value, top, bottom), dp(2), paint);
            }
        }
    }

    private static boolean joins(Point before, Point after) {
        return before.value != null && after.value != null && after.time - before.time <= ChartScale.GAP_MS;
    }

    private void drawSelection(Canvas canvas, Point point, long newest, float left, float right, float top, float bottom) {
        float pointer = x(point.time, newest, left, right);
        paint.setColor(accent);
        paint.setStrokeWidth(dp(1));
        canvas.drawLine(pointer, top, pointer, bottom, paint);
        float sampleY = top;
        if (point.value != null) {
            sampleY = y(point.value, top, bottom);
            paint.setAlpha(120);
            canvas.drawLine(left, sampleY, right, sampleY, paint);
            paint.setAlpha(255);
            canvas.drawCircle(pointer, sampleY, dp(4), paint);
            paint.setColor(TOOLTIP);
            canvas.drawCircle(pointer, sampleY, dp(2), paint);
        }

        float padding = dp(6);
        float inset = dp(2);
        float availableWidth = right - left - 2 * (padding + inset);
        if (availableWidth <= 0) return;
        textPaint.setTextSize(sp(11));
        float lineHeight = textPaint.descent() - textPaint.ascent();
        float height = 2 * (lineHeight + padding);
        if (height + 2 * inset > bottom - top) return;
        String value = TextUtils.ellipsize(selectedValue, textPaint, availableWidth, TextUtils.TruncateAt.END).toString();
        String time = TextUtils.ellipsize(selectedTime, textPaint, availableWidth, TextUtils.TruncateAt.END).toString();
        float width = Math.max(textPaint.measureText(value), textPaint.measureText(time)) + 2 * padding;
        float tooltipX = ChartScale.tooltipLeft(pointer, width, left + inset, right - inset, dp(8));
        float tooltipY = sampleY < plot.centerY() ? bottom - inset - height : top + inset;
        float radius = dp(5);
        paint.setColor(TOOLTIP);
        canvas.drawRoundRect(tooltipX, tooltipY, tooltipX + width, tooltipY + height, radius, radius, paint);
        paint.setColor(GRID);
        paint.setStyle(Paint.Style.STROKE);
        canvas.drawRoundRect(tooltipX, tooltipY, tooltipX + width, tooltipY + height, radius, radius, paint);
        paint.setStyle(Paint.Style.FILL);
        float baseline = tooltipY + padding - textPaint.ascent();
        textPaint.setColor(TEXT);
        canvas.drawText(value, tooltipX + padding, baseline, textPaint);
        textPaint.setColor(MUTED);
        canvas.drawText(time, tooltipX + padding, baseline + lineHeight, textPaint);
    }

    @Override public boolean onTouchEvent(MotionEvent event) {
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                if (points.isEmpty() || !plot.contains(event.getX(), event.getY())) return false;
                downX = event.getX();
                downY = event.getY();
                setPressed(true);
                return true;
            case MotionEvent.ACTION_MOVE:
                if (isPressed() && !scrubbing) {
                    float horizontal = Math.abs(event.getX() - downX);
                    float vertical = Math.abs(event.getY() - downY);
                    if (horizontal > touchSlop && horizontal > vertical) {
                        scrubbing = true;
                        allowParentInterception(false);
                        setPressed(false);
                    } else if (vertical > touchSlop) {
                        setPressed(false);
                    }
                }
                if (scrubbing) selectAt(event.getX());
                return true;
            case MotionEvent.ACTION_UP:
                if (scrubbing) selectAt(event.getX());
                else if (isPressed()) performClick();
                finishGesture();
                return true;
            case MotionEvent.ACTION_POINTER_DOWN:
            case MotionEvent.ACTION_CANCEL:
                finishGesture();
                return true;
            default:
                return true;
        }
    }

    private void finishGesture() {
        if (scrubbing) allowParentInterception(true);
        scrubbing = false;
        setPressed(false);
    }

    private void allowParentInterception(boolean allowed) {
        ViewParent parent = getParent();
        if (parent != null) parent.requestDisallowInterceptTouchEvent(!allowed);
    }

    @Override public boolean performClick() {
        if (isPressed()) selectAt(downX);
        else updateSelection(points.size() - 1);
        super.performClick();
        return true;
    }

    @Override public boolean onKeyDown(int keyCode, KeyEvent event) {
        if (keyCode == KeyEvent.KEYCODE_DPAD_LEFT && stepSelection(-1)) return true;
        if (keyCode == KeyEvent.KEYCODE_DPAD_RIGHT && stepSelection(1)) return true;
        if (keyCode == KeyEvent.KEYCODE_ESCAPE && updateSelection(-1)) return true;
        return super.onKeyDown(keyCode, event);
    }

    @Override protected void onFocusChanged(boolean focused, int direction, Rect previousRect) {
        super.onFocusChanged(focused, direction, previousRect);
        invalidate();
    }

    @Override public void onInitializeAccessibilityNodeInfo(AccessibilityNodeInfo info) {
        super.onInitializeAccessibilityNodeInfo(info);
        int index = selection >= 0 ? selection : points.size() - 1;
        if (index > 0) info.addAction(new AccessibilityNodeInfo.AccessibilityAction(ACTION_PREVIOUS_SAMPLE, "Previous sample"));
        if (index >= 0 && index < points.size() - 1) {
            info.addAction(new AccessibilityNodeInfo.AccessibilityAction(ACTION_NEXT_SAMPLE, "Next sample"));
        }
    }

    @Override public boolean performAccessibilityAction(int action, Bundle arguments) {
        if (action == ACTION_PREVIOUS_SAMPLE || action == ACTION_NEXT_SAMPLE) {
            boolean changed = stepSelection(action == ACTION_PREVIOUS_SAMPLE ? -1 : 1);
            if (changed) sendAccessibilityEvent(AccessibilityEvent.TYPE_VIEW_SELECTED);
            return changed;
        }
        return super.performAccessibilityAction(action, arguments);
    }

    private boolean stepSelection(int direction) {
        int index = selection >= 0 ? selection : points.size() - 1;
        int next = selection < 0 && direction > 0 ? index : index + direction;
        return next >= 0 && next < points.size() && updateSelection(next);
    }

    private void selectAt(float position) {
        if (points.isEmpty() || plot.isEmpty()) return;
        float ratio = Math.max(0, Math.min(1, (position - plot.left) / plot.width()));
        long target = points.get(points.size() - 1).time - Math.round((1.0 - ratio) * windowMs);
        long radius = Math.round(dp(16) * windowMs / (double) plot.width());
        updateSelection(ChartScale.nearestSample(points.size(), sampleTime, target, radius));
    }

    private boolean updateSelection(int index) {
        if (index == selection) return false;
        selection = index;
        refreshDescription();
        invalidate();
        return true;
    }

    private void refreshDescription() {
        if (points.isEmpty()) {
            setContentDescription(title + " chart. Waiting for samples.");
            return;
        }
        Point point = points.get(selection >= 0 ? selection : points.size() - 1);
        selectedValue = point.value == null ? "Unavailable" : "%".equals(unit)
                ? String.format(Locale.getDefault(), "%.1f%%", point.value) : numberFormat.format(point.value) + " " + unit;
        selectedTime = timeFormat.format(new Date(point.time));
        String source = selection >= 0 ? "Selected reading: " : "Latest reading: ";
        setContentDescription(title + " chart. " + source + selectedValue + " at " + selectedTime);
    }

    private float x(long time, long newest, float left, float right) {
        return right - (right - left) * (newest - time) / windowMs;
    }

    private float y(double value, float top, float bottom) {
        return (float) (bottom - (bottom - top) * (value - floor) / (ceiling - floor));
    }

    private String axisLabel(double value) {
        return numberFormat.format(value) + ("%".equals(unit) ? "%" : "");
    }

    private float dp(int value) {
        return value * getResources().getDisplayMetrics().density;
    }

    private float sp(int value) {
        return TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, value, getResources().getDisplayMetrics());
    }
}
