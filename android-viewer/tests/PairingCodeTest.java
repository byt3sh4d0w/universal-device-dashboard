package io.universaldevicedashboard.viewer;

import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.Base64;

public final class PairingCodeTest {
    public static void main(String[] args) {
        byte[] fingerprint = new byte[32];
        byte[] secret = new byte[16];
        Arrays.fill(fingerprint, (byte) 0xfe);
        Arrays.fill(secret, (byte) 0x81);
        byte[] payload = ByteBuffer.allocate(54).put(new byte[]{(byte) 192, (byte) 168, 1, 20})
                .putShort((short) 7443).put(fingerprint).put(secret).array();
        String code = encode(payload);
        PairingCode parsed = PairingCode.parse("\n" + code + "\n");
        if (!"192.168.1.20".equals(parsed.address.getHostAddress()) || parsed.port != 7443
                || !Arrays.equals(parsed.fingerprint, fingerprint) || !Arrays.equals(parsed.secret, secret)) {
            throw new AssertionError("Pairing fields changed in transit");
        }

        PairingCode modern = PairingCode.parse("UDD2-" + code.substring(5));
        if (!parsed.legacy || modern.legacy || !Arrays.equals(modern.fingerprint, fingerprint)) {
            throw new AssertionError("Pairing version changed");
        }
        requireRejected("UDD9-" + code.substring(5));
        requireRejected(code.substring(0, code.length() - 1));
        requireRejected(code.substring(0, code.length() - 1) + "!");
        requireRejected(code.substring(0, code.length() - 1) + "=");

        byte[] invalid = payload.clone();
        ByteBuffer.wrap(invalid).putShort(4, (short) 0);
        requireRejected(encode(invalid));
        invalid = payload.clone();
        ByteBuffer.wrap(invalid).putInt(0, 0x08080808);
        requireRejected(encode(invalid));
        System.out.println("Pairing code round trip and six rejection cases passed.");
    }

    private static String encode(byte[] payload) {
        return "UDD1-" + Base64.getUrlEncoder().withoutPadding().encodeToString(payload);
    }

    private static void requireRejected(String text) {
        try {
            PairingCode.parse(text);
            throw new AssertionError("Accepted an invalid pairing code");
        } catch (IllegalArgumentException expected) {
            // Expected for all malformed and non-local endpoints.
        }
    }
}
