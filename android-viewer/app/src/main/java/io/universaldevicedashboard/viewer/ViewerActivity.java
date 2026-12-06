package io.universaldevicedashboard.viewer;

import android.app.Activity;
import android.app.Dialog;
import android.content.Context;
import android.content.Intent;
import android.content.res.ColorStateList;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.provider.MediaStore;
import android.text.InputFilter;
import android.text.InputType;
import android.view.View;
import android.view.ViewGroup;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.AdapterView;
import android.widget.ArrayAdapter;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Spinner;
import android.widget.TextView;

import java.io.IOException;
import java.net.Socket;
import java.net.InetAddress;
import java.net.UnknownHostException;
import java.security.GeneralSecurityException;
import java.text.DateFormat;
import java.util.Date;
import java.util.ArrayDeque;
import java.util.Locale;
import java.util.List;
import java.util.Collections;
import java.util.concurrent.ThreadLocalRandom;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;

import javax.net.ssl.SSLHandshakeException;

public final class ViewerActivity extends Activity {
    private static final int TEXT = 0xfff1f5f9;
    private static final int MUTED = 0xff94a3b8;
    private static final int PAGE = 0xff0b0e15;
    private static final int SURFACE = 0xff151925;
    private static final int ELEVATED = 0xff1b2030;
    private static final int BORDER = 0xff303442;
    private static final int ACCENT = 0xffa78bfa;
    private static final int LIVE = 0xff4ade80;
    private static final int WARNING = 0xfff59e0b;
    private static final int POLL_MS = 2_000;
    private static final int RETRY_MS = 5_000;
    private static final int STALE_MS = 7_000;
    private static final int QR_CAMERA = 1;
    private static final int QR_IMAGE = 2;

    private final Handler ticker = new Handler(Looper.getMainLooper());
    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private final ScheduledExecutorService deadlines = Executors.newSingleThreadScheduledExecutor();
    private final Runnable poll = this::poll;

    private LinearLayout pairingPanel;
    private LinearLayout monitoring;
    private LinearLayout performance;
    private LinearLayout devices;
    private ScrollView scroll;
    private TextView detailAvailability;
    private TextView overviewAvailability;
    private final Button[] tabs = new Button[3];
    private final int[] savedScroll = new int[3];
    private int selectedTab;
    private boolean hasMonitoringView;
    private EditText code;
    private TextView connectionStatus;
    private TextView sampleTime;
    private TextView uptime;
    private TextView nearby;
    private Button pauseButton;
    private Button reconnectButton;
    private Button forgetButton;
    private CheckBox rememberPc;
    private TrustedPcStore trustedPcStore;
    private PcDiscovery discovery;
    private List<PcDiscovery.Pc> nearbyPcs = Collections.emptyList();
    private MetricCard cpuCard;
    private MetricCard memoryCard;
    private MetricCard gpuCard;
    private MetricCard storageCard;
    private MetricCard receiveCard;
    private MetricCard transmitCard;
    private MetricCard batteryCard;
    private MetricCard temperatureCard;
    private CoreCard coreCard;

    private ViewerLink pairing;
    private ViewerLink savedPc;
    private boolean rememberCurrent;
    private Socket pendingSocket;
    private boolean foreground;
    private boolean paused;
    private boolean inFlight;
    private boolean closed;
    private int generation;
    private long lastSequence;
    private long receivedAt;
    private int failures;
    private String skippedEndpoint;

    @Override public void onCreate(Bundle savedState) {
        super.onCreate(savedState);
        LinearLayout root = column();
        root.setBackgroundColor(PAGE);
        scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.setBackgroundColor(PAGE);
        LinearLayout content = column();
        content.setPadding(dp(16), dp(16), dp(16), dp(20));
        scroll.addView(content);
        root.addView(scroll, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));
        setContentView(root);
        getWindow().setStatusBarColor(PAGE);
        getWindow().setNavigationBarColor(PAGE);

        TextView heading = label(content, "UDD Mobile", 25, TEXT);
        heading.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        heading.setAccessibilityHeading(true);
        connectionStatus = label(content, "", 14, MUTED);
        connectionStatus.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);

        devices = column();
        content.addView(devices, width());
        pairingPanel = panel(devices);
        TextView pairTitle = label(pairingPanel, "Connect to your PC", 20, TEXT);
        pairTitle.setAccessibilityHeading(true);
        label(pairingPanel, "Connect to the same Wi‑Fi. On the PC, open Devices → Remote devices and start sharing.", 14, MUTED);
        nearby = label(pairingPanel, "Looking for PCs nearby…", 13, MUTED);
        discovery = new PcDiscovery(this, this::nearbyChanged);
        code = new EditText(this);
        code.setSingleLine(true);
        code.setHint("Paste pairing code");
        code.setTextColor(TEXT);
        code.setHintTextColor(MUTED);
        code.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        code.setFilters(new InputFilter[]{new InputFilter.LengthFilter(128)});
        code.setSaveEnabled(false);
        code.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        pairingPanel.addView(code, width());
        rememberPc = new CheckBox(this);
        rememberPc.setText("Remember this PC");
        rememberPc.setChecked(true);
        pairingPanel.addView(rememberPc, width());
        button(pairingPanel, "Connect", this::connect);
        LinearLayout qrActions = new LinearLayout(this);
        pairingPanel.addView(qrActions, width());
        button(qrActions, "Scan QR", () -> chooseQr(QR_CAMERA));
        button(qrActions, "Open QR image", () -> chooseQr(QR_IMAGE));
        reconnectButton = button(pairingPanel, "Reconnect to trusted PC", () -> {
            if (savedPc != null) beginMonitoring(savedPc, true);
        });
        forgetButton = button(pairingPanel, "Forget trusted PC", this::forgetPc);
        showTrustedActions();

        monitoring = column();
        content.addView(monitoring, width());
        LinearLayout controls = new LinearLayout(this);
        monitoring.addView(controls, width());
        pauseButton = button(controls, "Pause live updates", this::togglePause);
        button(controls, "Disconnect", this::disconnect);
        sampleTime = label(monitoring, "", 13, MUTED);
        uptime = label(monitoring, "", 14, TEXT);

        cpuCard = new MetricCard(this, monitoring, "CPU", ACCENT, true);
        memoryCard = new MetricCard(this, monitoring, "Memory", 0xff60a5fa, false);
        gpuCard = new MetricCard(this, monitoring, "GPU", 0xff2dd4bf, true);
        storageCard = new MetricCard(this, monitoring, "Storage", 0xfffbbf24, false);
        receiveCard = new MetricCard(this, monitoring, "Network download", 0xff38bdf8, "Mb/s");
        transmitCard = new MetricCard(this, monitoring, "Network upload", 0xfff472b6, "Mb/s");
        batteryCard = new MetricCard(this, monitoring, "Battery", LIVE, false);
        temperatureCard = new MetricCard(this, monitoring, "GPU temperature", WARNING, "°C");
        overviewAvailability = label(content, "Pair a PC in Devices to see live readings.", 14, MUTED);
        performance = column();
        content.addView(performance, width());
        TextView performanceTitle = label(performance, "Performance", 20, TEXT);
        performanceTitle.setAccessibilityHeading(true);
        detailAvailability = label(performance, "Pair a PC in Devices to inspect logical CPU activity.", 14, MUTED);
        coreCard = new CoreCard(this, performance);

        LinearLayout navigation = new LinearLayout(this);
        navigation.setBackgroundColor(ELEVATED);
        navigation.setPadding(dp(8), dp(4), dp(8), dp(8));
        root.addView(navigation, width());
        String[] destinations = {"Overview", "Performance", "Devices"};
        for (int index = 0; index < destinations.length; index++) {
            int destination = index;
            tabs[index] = button(navigation, destinations[index], () -> selectTab(destination));
            tabs[index].setPadding(dp(2), 0, dp(2), 0);
        }
        selectTab(savedState == null ? 2 : savedState.getInt("selectedTab", 2));
        status("Enter your PC’s pairing code.", MUTED);
        trustedPcStore = new TrustedPcStore(this);
        worker.execute(this::restoreTrustedPc);
    }

    @Override protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        state.putInt("selectedTab", selectedTab);
    }

    private void selectTab(int destination) {
        if (destination < 0 || destination >= tabs.length) destination = 2;
        savedScroll[selectedTab] = scroll.getScrollY();
        selectedTab = destination;
        updateSections();
        int target = savedScroll[destination];
        scroll.post(() -> scroll.scrollTo(0, target));
    }

    private void updateSections() {
        monitoring.setVisibility(selectedTab == 0 && hasMonitoringView ? View.VISIBLE : View.GONE);
        overviewAvailability.setVisibility(selectedTab == 0 && !hasMonitoringView ? View.VISIBLE : View.GONE);
        performance.setVisibility(selectedTab == 1 ? View.VISIBLE : View.GONE);
        detailAvailability.setVisibility(hasMonitoringView ? View.GONE : View.VISIBLE);
        coreCard.card.content.setVisibility(hasMonitoringView ? View.VISIBLE : View.GONE);
        devices.setVisibility(selectedTab == 2 ? View.VISIBLE : View.GONE);
        for (int index = 0; index < tabs.length; index++) {
            tabs[index].setSelected(index == selectedTab);
            tabs[index].setTextColor(index == selectedTab ? ACCENT : TEXT);
        }
    }

    @SuppressWarnings("deprecation") // Activity result APIs avoid an AndroidX dependency for this native viewer.
    private void chooseQr(int request) {
        generation++;
        Intent intent = request == QR_CAMERA ? new Intent(MediaStore.ACTION_IMAGE_CAPTURE)
                : new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("image/*");
        try {
            startActivityForResult(intent, request);
        } catch (android.content.ActivityNotFoundException unavailable) {
            status("QR capture is unavailable. Open a QR image or paste the code.", WARNING);
        }
    }

    @SuppressWarnings("deprecation") // This build supports Android 10 and newer.
    @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (result != RESULT_OK || data == null || (request != QR_CAMERA && request != QR_IMAGE)) return;
        status("Reading pairing QR…", MUTED);
        worker.execute(() -> {
            String decoded;
            try {
                if (request == QR_CAMERA) {
                    Bundle extras = data.getExtras();
                    decoded = QrPairing.decode(extras == null ? null : (Bitmap) extras.get("data"));
                } else {
                    try (var bounds = getContentResolver().openInputStream(data.getData());
                         var image = getContentResolver().openInputStream(data.getData())) {
                        decoded = QrPairing.decode(bounds, image);
                    }
                }
            } catch (IOException | com.google.zxing.ReaderException | RuntimeException invalid) {
                runOnUiThread(() -> {
                    if (!closed && pairing == null) status("Could not read a UDD pairing QR. Move closer or paste the code.", WARNING);
                });
                return;
            }
            runOnUiThread(() -> {
                if (closed || pairing != null) return;
                code.setText(decoded);
                status("Pairing code ready. Tap Connect to verify your PC.", MUTED);
            });
        });
    }

    @Override protected void onResume() {
        super.onResume();
        foreground = true;
        discovery.start();
        if (pairing != null && !paused) status("Updating…", MUTED);
        schedulePoll(0);
    }

    @Override protected void onPause() {
        foreground = false;
        discovery.stop();
        generation++;
        ticker.removeCallbacks(poll);
        cancelPendingRead();
        super.onPause();
    }

    @Override protected void onDestroy() {
        closed = true;
        ticker.removeCallbacks(poll);
        cancelPendingRead();
        worker.shutdown();
        deadlines.shutdown();
        super.onDestroy();
    }

    private void connect() {
        PairingCode parsed;
        try {
            parsed = PairingCode.parse(code.getText().toString());
        } catch (IllegalArgumentException invalid) {
            status(invalid.getMessage(), WARNING);
            return;
        }
        code.getText().clear();
        ((InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE))
                .hideSoftInputFromWindow(code.getWindowToken(), 0);
        beginMonitoring(new ViewerLink(parsed), rememberPc.isChecked());
    }

    private void beginMonitoring(ViewerLink link, boolean remember) {
        pairing = link;
        rememberCurrent = remember;
        generation++;
        paused = false;
        lastSequence = 0;
        receivedAt = 0;
        failures = 0;
        skippedEndpoint = null;
        hasMonitoringView = true;
        pauseButton.setText("Pause live updates");
        pauseButton.setEnabled(true);
        sampleTime.setText("");
        uptime.setText("Uptime · Waiting for a sample");
        clearMetrics();
        selectTab(0);
        status(link.enrolled ? "Reconnecting to your trusted PC…" : "Verifying PC identity…", MUTED);
        schedulePoll(0);
    }

    private void restoreTrustedPc() {
        try {
            ViewerLink restored = trustedPcStore.load();
            runOnUiThread(() -> {
                if (closed || generation != 0 || restored == null) return;
                savedPc = restored;
                showTrustedActions();
                if (code.length() == 0 && pairing == null) beginMonitoring(restored, true);
            });
        } catch (GeneralSecurityException | IOException | IllegalArgumentException unavailable) {
            runOnUiThread(() -> {
                if (!closed && generation == 0) status("Saved PC unavailable. Enter a new pairing code.", WARNING);
            });
        }
    }

    private void clearMetrics() {
        for (MetricCard card : new MetricCard[]{cpuCard, memoryCard, gpuCard, storageCard,
                receiveCard, transmitCard, batteryCard, temperatureCard}) card.clear();
        coreCard.clear();
    }

    private void remember(ViewerLink link) {
        savedPc = link;
        showTrustedActions();
        worker.execute(() -> {
            try {
                trustedPcStore.save(link);
            } catch (GeneralSecurityException | IOException unavailable) {
                runOnUiThread(() -> {
                    if (!closed && pairing == link) status("Connected · Could not remember this PC", WARNING);
                });
            }
        });
    }

    private void forgetPc() {
        ViewerLink previous = savedPc;
        savedPc = null;
        showTrustedActions();
        worker.execute(() -> {
            if (!trustedPcStore.forget()) runOnUiThread(() -> {
                if (!closed && savedPc == null) {
                    savedPc = previous;
                    showTrustedActions();
                    status("Could not remove the saved PC.", WARNING);
                }
            });
        });
    }

    private void showTrustedActions() {
        int visibility = savedPc == null ? View.GONE : View.VISIBLE;
        reconnectButton.setVisibility(visibility);
        forgetButton.setVisibility(visibility);
    }

    private void disconnect() {
        pairing = null;
        generation++;
        ticker.removeCallbacks(poll);
        cancelPendingRead();
        hasMonitoringView = false;
        clearMetrics();
        selectTab(2);
        status("Disconnected. Enter a pairing code to connect again.", MUTED);
    }

    private void togglePause() {
        paused = !paused;
        generation++;
        ticker.removeCallbacks(poll);
        pauseButton.setText(paused ? "Resume live updates" : "Pause live updates");
        if (paused) {
            cancelPendingRead();
            status("Paused", WARNING);
        }
        else {
            status("Updating…", MUTED);
            schedulePoll(0);
        }
    }

    private void schedulePoll(long delay) {
        ticker.removeCallbacks(poll);
        if (!closed && foreground && pairing != null && !paused) ticker.postDelayed(poll, delay);
    }

    private void poll() {
        if (inFlight || closed || !foreground || paused || pairing == null) return;
        inFlight = true;
        ViewerLink current = failures > 0 ? discoveredRoute(pairing) : pairing;
        Socket socket = new Socket();
        pendingSocket = socket;
        int request = generation;
        worker.execute(() -> {
            RemoteSnapshot sample = null;
            String error = null;
            boolean permanent = false;
            try {
                sample = PcConnection.receive(current, socket, deadlines);
            } catch (PcConnection.Rejected rejected) {
                error = rejected.getMessage();
                permanent = true;
            } catch (SSLHandshakeException | GeneralSecurityException rejected) {
                error = "Could not verify the PC’s identity.";
                permanent = !current.enrolled;
            } catch (IOException unreachable) {
                error = "Reconnecting… Check Wi‑Fi and that PC sharing is on.";
            } catch (java.util.concurrent.RejectedExecutionException closing) {
                return;
            }
            RemoteSnapshot result = sample;
            String message = error;
            boolean rejected = permanent;
            runOnUiThread(() -> completePoll(request, current, result, message, rejected));
        });
    }

    private void completePoll(int request, ViewerLink attempted, RemoteSnapshot sample, String error, boolean rejected) {
        inFlight = false;
        pendingSocket = null;
        if (closed) return;
        if (request != generation || !foreground || paused || pairing == null) {
            schedulePoll(0);
            return;
        }
        if (rejected) {
            pairing = null;
            pauseButton.setEnabled(false);
            status(receivedAt == 0 ? error : error + " Showing the last sample.", WARNING);
            return;
        }
        if (sample == null && error == null) {
            if (rememberCurrent) remember(pairing);
            status("Paired · Waiting for a PC sample", MUTED);
            schedulePoll(0);
            return;
        }
        if (sample == null) {
            failures = Math.min(5, failures + 1);
            if (attempted != pairing) skippedEndpoint = endpointName(attempted);
            String state = failures > 2 ? "Disconnected · Retrying. " + error : error;
            status(receivedAt == 0 ? state : state + " Showing the last sample.", WARNING);
            long wait = Math.min(30_000, RETRY_MS * (1L << Math.min(failures - 1, 3)));
            schedulePoll(wait + ThreadLocalRandom.current().nextInt(500));
            return;
        }
        failures = 0;
        skippedEndpoint = null;
        if (attempted != pairing) {
            pairing = attempted;
            if (rememberCurrent) remember(attempted);
        }
        if (sample.sequence != lastSequence) {
            if (sample.sequence < lastSequence) clearMetrics();
            lastSequence = sample.sequence;
            receivedAt = SystemClock.elapsedRealtime();
            showSample(sample);
            status("Live · Updating every 2 seconds", LIVE);
        } else if (SystemClock.elapsedRealtime() - receivedAt > STALE_MS) {
            status("Waiting for a fresh PC sample", WARNING);
        }
        schedulePoll(POLL_MS);
    }

    private void nearbyChanged(List<PcDiscovery.Pc> pcs) {
        nearbyPcs = pcs;
        skippedEndpoint = null;
        String message = pcs.isEmpty() ? "Looking for PCs nearby…"
                : pcs.size() == 1 ? "1 UDD PC nearby" : pcs.size() + " UDD PCs nearby";
        nearby.setText(message);
        if (foreground && pairing != null && pairing.enrolled && failures > 0 && !inFlight && !pcs.isEmpty()) {
            schedulePoll(0);
        }
    }

    private ViewerLink discoveredRoute(ViewerLink previous) {
        if (!previous.enrolled) return previous;
        String prefix = previous.fingerprintPrefix();
        for (PcDiscovery.Pc pc : nearbyPcs) {
            String endpoint = pc.address + ":" + pc.port;
            if (!pc.fingerprintPrefix.equals(prefix) || endpoint.equals(skippedEndpoint)
                    || endpoint.equals(endpointName(previous))) continue;
            try {
                return previous.at(InetAddress.getByName(pc.address), pc.port);
            } catch (UnknownHostException invalid) {
                // Discovery supplies a validated numeric IPv4 address.
            }
        }
        return previous;
    }

    private static String endpointName(ViewerLink link) {
        return link.endpoint.address.getHostAddress() + ":" + link.endpoint.port;
    }

    private void cancelPendingRead() {
        if (pendingSocket != null) PcConnection.close(pendingSocket);
    }

    private void showSample(RemoteSnapshot sample) {
        Locale locale = Locale.getDefault();
        cpuCard.append(sample.sampledAt, sample.cpu, percent(sample.cpu, sample.cpuStatus), "Utilization");
        gpuCard.append(sample.sampledAt, sample.gpu, percent(sample.gpu, sample.gpuStatus), "Utilization");
        storageCard.append(sample.sampledAt, sample.storage, percent(sample.storage, sample.storageStatus), "Used space");
        Double memoryPercent = sample.memoryTotal == null ? null : 100.0 * sample.memoryUsed / sample.memoryTotal;
        String memory = sample.memoryTotal == null ? "" : String.format(locale,
                "%.2f / %.2f GiB used", sample.memoryUsed / 1_073_741_824d, sample.memoryTotal / 1_073_741_824d);
        memoryCard.append(sample.sampledAt, memoryPercent, percent(memoryPercent, sample.memoryStatus), memory);
        coreCard.append(sample);
        appendRate(receiveCard, sample.sampledAt, sample.receiveBytesPerSecond, sample.receiveStatus);
        appendRate(transmitCard, sample.sampledAt, sample.transmitBytesPerSecond, sample.transmitStatus);
        batteryCard.append(sample.sampledAt, sample.battery, percent(sample.battery, sample.batteryStatus), "PC battery charge");
        String temperature = sample.gpuTemperature == null ? sample.gpuTemperatureStatus
                : String.format(locale, "%.1f °C", sample.gpuTemperature);
        temperatureCard.append(sample.sampledAt, sample.gpuTemperature, temperature, "Hottest reported PC GPU");
        String elapsed = sample.uptime == null ? sample.uptimeStatus : String.format(locale, "%dd %dh %dm",
                sample.uptime / 86_400, sample.uptime % 86_400 / 3_600, sample.uptime % 3_600 / 60);
        uptime.setText("Uptime · " + elapsed);
        sampleTime.setText("Last PC sample " + DateFormat.getTimeInstance().format(new Date(sample.sampledAt)));
    }

    private static void appendRate(MetricCard card, long time, Double bytesPerSecond, String missing) {
        Double megabits = bytesPerSecond == null ? null : bytesPerSecond / 125_000d;
        String detail = bytesPerSecond == null ? missing
                : String.format(Locale.getDefault(), "%.1f KiB/s", bytesPerSecond / 1024);
        card.append(time, megabits, detail, "Throughput graph in Mb/s");
    }

    private void status(String message, int color) {
        connectionStatus.setTextColor(color);
        if (!message.contentEquals(connectionStatus.getText())) connectionStatus.setText(message);
    }

    private void inspectChart(String title, PerformanceChart source) {
        Dialog dialog = new Dialog(this, android.R.style.Theme_Material_NoActionBar);
        LinearLayout content = column();
        content.setBackgroundColor(PAGE);
        content.setPadding(dp(16), dp(8), dp(16), dp(8));
        LinearLayout header = new LinearLayout(this);
        content.addView(header, width());
        TextView heading = label(header, title + " chart", 20, TEXT);
        heading.setLayoutParams(new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        heading.setAccessibilityHeading(true);
        Button done = button(header, "Done", dialog::dismiss);
        done.setLayoutParams(new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(48)));
        label(content, "Frozen samples · Drag across the graph to inspect readings", 13, MUTED);
        PerformanceChart chart = source.inspectionCopy();
        content.addView(chart, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));

        LinearLayout actions = new LinearLayout(this);
        content.addView(actions, width());
        Spinner ranges = new Spinner(this, Spinner.MODE_DROPDOWN);
        ranges.setContentDescription("Chart time range");
        ranges.setMinimumHeight(dp(48));
        actions.addView(ranges, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        long[] windows = chart.inspectionWindows();
        String[] choices = new String[windows.length + 1];
        choices[0] = "Auto";
        for (int index = 0; index < windows.length; index++) {
            long duration = windows[index];
            choices[index + 1] = duration < 60_000 ? duration / 1_000 + " sec" : duration / 60_000 + " min";
        }
        ArrayAdapter<String> options = new ArrayAdapter<>(this, android.R.layout.simple_spinner_item, choices);
        options.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
        ranges.setAdapter(options);
        final Button earlier = button(actions, "Earlier", () -> chart.pan(false));
        final Button later = button(actions, "Later", () -> chart.pan(true));
        Runnable updateControls = () -> {
            earlier.setEnabled(chart.canPan(false));
            later.setEnabled(chart.canPan(true));
        };
        earlier.setOnClickListener(view -> { chart.pan(false); updateControls.run(); });
        later.setOnClickListener(view -> { chart.pan(true); updateControls.run(); });
        ranges.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(AdapterView<?> parent, View view, int position, long id) {
                chart.inspectWindow(position == 0 ? 0 : windows[position - 1]);
                updateControls.run();
            }

            @Override public void onNothingSelected(AdapterView<?> parent) {}
        });
        updateControls.run();
        dialog.setContentView(content);
        dialog.show();
    }

    private static final class MetricCard {
        private final LinearLayout content;
        private final TextView value;
        private final TextView detail;
        private final PerformanceChart chart;
        private final Button expand;

        MetricCard(ViewerActivity owner, LinearLayout parent, String title, int accent, boolean adaptiveScale) {
            this(owner, parent, title, accent, adaptiveScale, null);
        }

        MetricCard(ViewerActivity owner, LinearLayout parent, String title, int accent, String unit) {
            this(owner, parent, title, accent, false, unit);
        }

        private MetricCard(ViewerActivity owner, LinearLayout parent, String title, int accent,
                boolean adaptiveScale, String unit) {
            LinearLayout card = owner.surface();
            content = card;
            LinearLayout.LayoutParams layout = width();
            layout.topMargin = owner.dp(10);
            parent.addView(card, layout);
            TextView name = owner.label(card, title, 15, TEXT);
            name.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
            name.setAccessibilityHeading(true);
            value = owner.label(card, "—", 23, accent);
            value.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
            detail = owner.label(card, "", 12, MUTED);
            detail.setMinLines(2);
            name.setPadding(0, 0, 0, 0);
            value.setPadding(0, 0, 0, 0);
            detail.setPadding(0, 0, 0, 0);
            chart = unit == null ? new PerformanceChart(owner, title, accent, adaptiveScale)
                    : new PerformanceChart(owner, title, accent, unit);
            LinearLayout.LayoutParams chartLayout = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, owner.dp(156));
            card.addView(chart, chartLayout);
            expand = owner.button(card, "Fullscreen chart", () -> owner.inspectChart(title, chart));
            expand.setContentDescription("Open " + title + " chart fullscreen");
            expand.setEnabled(false);
        }

        void append(long time, Double percent, String label, String context) {
            value.setText(label);
            detail.setText(context);
            chart.append(time, percent);
            expand.setEnabled(true);
        }

        void clear() {
            value.setText("—");
            detail.setText("");
            chart.clear();
            expand.setEnabled(false);
        }
    }

    private static final class CoreCard implements AdapterView.OnItemSelectedListener {
        private final MetricCard card;
        private final Spinner selector;
        private final ArrayDeque<RemoteSnapshot> history = new ArrayDeque<>();
        private int selected;
        private int count;

        CoreCard(ViewerActivity owner, LinearLayout parent) {
            card = new MetricCard(owner, parent, "CPU cores", ACCENT, true);
            selector = new Spinner(owner, Spinner.MODE_DROPDOWN);
            selector.setContentDescription("Select logical CPU");
            card.content.addView(selector, 1, width());
            selector.setVisibility(View.GONE);
            selector.setOnItemSelectedListener(this);
        }

        @Override public void onItemSelected(AdapterView<?> view, View row, int position, long id) {
            if (position == selected) return;
            selected = position;
            card.clear();
            for (RemoteSnapshot sample : history) plot(sample);
        }

        @Override public void onNothingSelected(AdapterView<?> view) {}

        void append(RemoteSnapshot sample) {
            if (!history.isEmpty() && sample.sampledAt < history.getLast().sampledAt) clear();
            if (sample.cores != null && sample.cores.length != count) {
                clear();
                count = sample.cores.length;
                String[] choices = new String[count];
                for (int index = 0; index < count; index++) choices[index] = "Logical CPU " + index;
                ArrayAdapter<String> options = new ArrayAdapter<>(selector.getContext(), android.R.layout.simple_spinner_item, choices);
                options.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
                selector.setAdapter(options);
                selector.setVisibility(View.VISIBLE);
            }
            if (!history.isEmpty() && sample.sampledAt == history.getLast().sampledAt) history.removeLast();
            history.addLast(sample);
            while (history.size() > ChartScale.MAX_POINTS ||
                    sample.sampledAt - history.getFirst().sampledAt > ChartScale.HISTORY_RETENTION_MS) {
                history.removeFirst();
            }
            plot(sample);
        }

        private void plot(RemoteSnapshot sample) {
            Double value = sample.cores == null || selected >= sample.cores.length ? null : sample.cores[selected];
            card.append(sample.sampledAt, value, percent(value, sample.coresStatus), "Logical processor utilization");
        }

        void clear() {
            history.clear();
            count = 0;
            selected = 0;
            selector.setAdapter(null);
            selector.setVisibility(View.GONE);
            card.clear();
        }
    }

    private LinearLayout column() {
        LinearLayout view = new LinearLayout(this);
        view.setOrientation(LinearLayout.VERTICAL);
        return view;
    }

    private LinearLayout panel(LinearLayout parent) {
        LinearLayout view = surface();
        LinearLayout.LayoutParams layout = width();
        layout.topMargin = dp(12);
        parent.addView(view, layout);
        return view;
    }

    private LinearLayout surface() {
        LinearLayout view = column();
        GradientDrawable background = new GradientDrawable();
        background.setColor(SURFACE);
        background.setCornerRadius(dp(16));
        background.setStroke(dp(1), BORDER);
        view.setBackground(background);
        view.setPadding(dp(14), dp(12), dp(14), dp(10));
        return view;
    }

    private TextView label(LinearLayout parent, String text, int size, int color) {
        TextView view = new TextView(this);
        view.setText(text);
        view.setTextSize(size);
        view.setTextColor(color);
        view.setPadding(0, dp(5), 0, dp(5));
        parent.addView(view, width());
        return view;
    }

    private Button button(LinearLayout parent, String text, Runnable action) {
        Button view = new Button(this);
        view.setText(text);
        view.setAllCaps(false);
        GradientDrawable shape = new GradientDrawable();
        shape.setCornerRadius(dp(10));
        shape.setColor(ELEVATED);
        shape.setStroke(dp(1), BORDER);
        view.setBackground(new RippleDrawable(ColorStateList.valueOf(Color.rgb(94, 72, 117)), shape, null));
        view.setTextColor(new ColorStateList(new int[][]{{-android.R.attr.state_enabled}, {}},
                new int[]{MUTED, TEXT}));
        view.setMinHeight(dp(48));
        view.setOnClickListener(clicked -> action.run());
        LinearLayout.LayoutParams layout = parent.getOrientation() == LinearLayout.VERTICAL
                ? width() : new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1);
        layout.topMargin = dp(6);
        if (parent.getOrientation() == LinearLayout.HORIZONTAL && parent.getChildCount() > 0) layout.setMarginStart(dp(8));
        parent.addView(view, layout);
        return view;
    }

    private static LinearLayout.LayoutParams width() {
        return new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private static String percent(Double value, String missing) {
        return value == null ? missing : String.format(Locale.getDefault(), "%.1f%%", value);
    }
}
