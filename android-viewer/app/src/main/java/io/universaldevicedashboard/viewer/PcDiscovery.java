package io.universaldevicedashboard.viewer;

import android.content.Context;
import android.net.nsd.NsdManager;
import android.net.nsd.NsdServiceInfo;
import android.os.Handler;
import android.os.Looper;

import java.net.Inet4Address;
import java.net.InetAddress;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** Foreground DNS-SD browse. Results are endpoint hints and carry no authority. */
@SuppressWarnings("deprecation") // The single-address resolver supports Android API 29.
final class PcDiscovery {
    private static final String SERVICE_TYPE = "_udd-viewer._tcp";
    private static final int MAX_SERVICES = 16;

    interface Listener {
        void onChanged(List<Pc> pcs);
    }

    static final class Pc {
        final String address;
        final String fingerprintPrefix;
        final int port;

        private Pc(String address, String fingerprintPrefix, int port) {
            this.address = address;
            this.fingerprintPrefix = fingerprintPrefix;
            this.port = port;
        }
    }

    private final Handler main = new Handler(Looper.getMainLooper());
    private final NsdManager manager;
    private final Listener listener;
    private final Map<String, Entry> services = new LinkedHashMap<>();
    private Browser browser;
    private Entry resolving;

    PcDiscovery(Context context, Listener listener) {
        this.manager = context.getSystemService(NsdManager.class);
        this.listener = listener;
    }

    /** Must be called from the Activity's main thread. */
    void start() {
        if (manager == null || browser != null) return;
        Browser current = new Browser(this);
        browser = current;
        try {
            manager.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, current);
        } catch (IllegalStateException | IllegalArgumentException | SecurityException exception) {
            browser = null;
        }
    }

    /** Must be called from the Activity's main thread. */
    void stop() {
        Browser current = browser;
        if (current == null) return;
        browser = null;
        services.clear();
        try {
            manager.stopServiceDiscovery(current);
        } catch (IllegalStateException | IllegalArgumentException | SecurityException exception) {
            // A failed or already stopped discovery has no active listener to remove.
        }
        publish();
    }

    private void found(Browser source, NsdServiceInfo service) {
        if (browser != source || services.size() >= MAX_SERVICES) return;
        String name = service.getServiceName();
        services.putIfAbsent(name, new Entry(service));
        resolveNext();
    }

    private void lost(Browser source, String name) {
        if (browser != source) return;
        Entry removed = services.remove(name);
        if (removed != null && removed.pc != null) publish();
    }

    private void resolveNext() {
        if (browser == null || resolving != null) return;
        for (Entry entry : services.values()) {
            if (entry.attempted) continue;
            entry.attempted = true;
            resolving = entry;
            try {
                manager.resolveService(entry.service, new Resolver(this, entry));
                return;
            } catch (IllegalStateException | IllegalArgumentException | SecurityException exception) {
                resolving = null;
            }
        }
    }

    private void resolved(Entry entry, NsdServiceInfo service) {
        if (resolving != entry) return;
        resolving = null;
        String name = entry.service.getServiceName();
        if (service != null && services.get(name) == entry && name.equals(service.getServiceName())) {
            entry.pc = candidate(name, service.getHost(), service.getPort());
            if (entry.pc != null) publish();
        }
        // Android 29 does not support cancelling resolution. A late callback can free the
        // resolver slot, and the entry identity keeps it from affecting a later browse.
        resolveNext();
    }

    private void publish() {
        List<Pc> pcs = new ArrayList<>(services.size());
        for (Entry entry : services.values()) {
            if (entry.pc != null) pcs.add(entry.pc);
        }
        listener.onChanged(Collections.unmodifiableList(pcs));
    }

    private static boolean isServiceType(String type) {
        return SERVICE_TYPE.equals(type) || (SERVICE_TYPE + ".").equals(type);
    }

    static String fingerprintPrefix(String name) {
        if (name == null || name.length() != 20 || !name.startsWith("udd-")) return null;
        for (int index = 4; index < name.length(); index++) {
            char digit = name.charAt(index);
            if ((digit < '0' || digit > '9') && (digit < 'a' || digit > 'f')) return null;
        }
        return name.substring(4);
    }

    static Pc candidate(String name, InetAddress address, int port) {
        String prefix = fingerprintPrefix(name);
        if (prefix == null || !(address instanceof Inet4Address) || !address.isSiteLocalAddress()
                || port <= 0 || port > 65535) return null;
        return new Pc(address.getHostAddress(), prefix, port);
    }

    private static final class Entry {
        final NsdServiceInfo service;
        boolean attempted;
        Pc pc;

        Entry(NsdServiceInfo service) { this.service = service; }
    }

    private static final class Resolver implements NsdManager.ResolveListener {
        private final PcDiscovery discovery;
        private final Entry entry;

        Resolver(PcDiscovery discovery, Entry entry) {
            this.discovery = discovery;
            this.entry = entry;
        }

        @Override public void onResolveFailed(NsdServiceInfo service, int error) {
            discovery.main.post(() -> discovery.resolved(entry, null));
        }

        @Override public void onServiceResolved(NsdServiceInfo service) {
            discovery.main.post(() -> discovery.resolved(entry, service));
        }
    }

    private static final class Browser implements NsdManager.DiscoveryListener {
        private final PcDiscovery discovery;

        Browser(PcDiscovery discovery) { this.discovery = discovery; }

        @Override public void onDiscoveryStarted(String serviceType) {}
        @Override public void onDiscoveryStopped(String serviceType) {}
        @Override public void onStopDiscoveryFailed(String serviceType, int error) {}

        @Override public void onStartDiscoveryFailed(String serviceType, int error) {
            discovery.main.post(() -> {
                if (discovery.browser == this) discovery.stop();
            });
        }

        @Override public void onServiceFound(NsdServiceInfo service) {
            if (isServiceType(service.getServiceType()) && fingerprintPrefix(service.getServiceName()) != null) {
                discovery.main.post(() -> discovery.found(this, service));
            }
        }

        @Override public void onServiceLost(NsdServiceInfo service) {
            String name = service.getServiceName();
            if (isServiceType(service.getServiceType()) && fingerprintPrefix(name) != null) {
                discovery.main.post(() -> discovery.lost(this, name));
            }
        }
    }
}
