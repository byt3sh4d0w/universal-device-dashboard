package io.universaldevicedashboard.viewer;

import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.security.cert.CertificateException;
import java.security.cert.X509Certificate;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.TimeUnit;

import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLSocket;
import javax.net.ssl.TrustManager;
import javax.net.ssl.X509TrustManager;

final class PcConnection {
    private static final int CONNECT_LIMIT_MS = 3_000;
    private static final int READ_LIMIT_MS = 5_000;
    private static final int EXCHANGE_LIMIT_MS = 7_000;

    private PcConnection() {}

    static RemoteSnapshot receive(ViewerLink link, Socket tcp, ScheduledExecutorService clock)
            throws GeneralSecurityException, IOException {
        PairingCode pairing = link.endpoint;
        try (tcp) {
            SSLContext tls = SSLContext.getInstance("TLSv1.3");
            tls.init(null, new TrustManager[]{new PinnedPc(pairing.fingerprint)}, null);
            ScheduledFuture<?> deadline = clock.schedule(() -> close(tcp), EXCHANGE_LIMIT_MS, TimeUnit.MILLISECONDS);
            try {
                tcp.connect(new InetSocketAddress(pairing.address, pairing.port), CONNECT_LIMIT_MS);
                try (SSLSocket socket = (SSLSocket) tls.getSocketFactory().createSocket(
                        tcp, pairing.address.getHostAddress(), pairing.port, true)) {
                    socket.setEnabledProtocols(new String[]{"TLSv1.3"});
                    socket.setSoTimeout(READ_LIMIT_MS);
                    // The code pins the PC's exact certificate. TLS verifies possession of its private key.
                    socket.startHandshake();
                    if (pairing.legacy) {
                        socket.getOutputStream().write(pairing.secret);
                        socket.getOutputStream().flush();
                        return RemoteSnapshot.read(socket.getInputStream());
                    }
                    java.io.OutputStream request = socket.getOutputStream();
                    request.write(link.enrolled ? 2 : 1);
                    request.write(link.token);
                    if (!link.enrolled) request.write(pairing.secret);
                    request.flush();
                    int reply = socket.getInputStream().read();
                    if (reply == 0) throw new Rejected(link.enrolled);
                    if (reply != 1) throw new IOException("Missing sharing response");
                    if (link.enrolled) return RemoteSnapshot.read(socket.getInputStream());
                    link.confirmEnrollment();
                    return null; // The next connection reads telemetry using the new credential.
                }
            } finally {
                deadline.cancel(false);
            }
        }
    }

    static final class Rejected extends IOException {
        Rejected(boolean enrolled) {
            super(enrolled ? "Phone access was revoked. Pair again from your PC."
                    : "Pairing code expired or was already used. Get a new code from your PC.");
        }
    }

    static void close(Socket socket) {
        try { socket.close(); } catch (IOException ignored) { /* The exchange reports its own failure. */ }
    }

    private static final class PinnedPc implements X509TrustManager {
        private final byte[] expected;

        PinnedPc(byte[] expected) {
            this.expected = expected;
        }

        @Override public void checkServerTrusted(X509Certificate[] chain, String authType)
                throws CertificateException {
            if (chain == null || chain.length == 0) throw new CertificateException("PC certificate missing");
            X509Certificate leaf = chain[0];
            leaf.checkValidity();
            try {
                byte[] digest = MessageDigest.getInstance("SHA-256").digest(leaf.getEncoded());
                if (!MessageDigest.isEqual(expected, digest)) throw new CertificateException("PC identity changed");
            } catch (NoSuchAlgorithmException unavailable) {
                throw new CertificateException("SHA-256 unavailable", unavailable);
            }
        }

        @Override public void checkClientTrusted(X509Certificate[] chain, String authType)
                throws CertificateException {
            throw new CertificateException("Only the paired PC may act as TLS server");
        }

        @Override public X509Certificate[] getAcceptedIssuers() {
            return new X509Certificate[0];
        }
    }
}
