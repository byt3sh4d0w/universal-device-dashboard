package io.universaldevicedashboard.viewer;

import java.net.InetAddress;
import java.net.UnknownHostException;
import java.util.Arrays;
import java.util.Base64;

final class PairingCode {
    private static final String LEGACY_PREFIX = "UDD1-";
    private static final String PREFIX = "UDD2-";
    private static final int ENCODED_LENGTH = 72;

    final InetAddress address;
    final int port;
    final byte[] fingerprint;
    final byte[] secret;
    final boolean legacy;

    PairingCode(InetAddress address, int port, byte[] fingerprint, byte[] secret, boolean legacy) {
        this.address = address;
        this.port = port;
        this.fingerprint = fingerprint;
        this.secret = secret;
        this.legacy = legacy;
    }

    static PairingCode parse(String code) {
        String text = code.trim();
        boolean legacy = text.startsWith(LEGACY_PREFIX);
        if ((!legacy && !text.startsWith(PREFIX)) || text.length() != PREFIX.length() + ENCODED_LENGTH) {
            throw new IllegalArgumentException("Paste the complete pairing code from the PC.");
        }
        byte[] decoded;
        try {
            decoded = Base64.getUrlDecoder().decode(text.substring(PREFIX.length()));
        } catch (IllegalArgumentException malformed) {
            throw new IllegalArgumentException("The pairing code contains invalid characters.");
        }
        try {
            if (decoded.length != 54) throw new IllegalArgumentException("The pairing code has the wrong length.");
            InetAddress address = InetAddress.getByAddress(Arrays.copyOf(decoded, 4));
            int port = Byte.toUnsignedInt(decoded[4]) * 256 + Byte.toUnsignedInt(decoded[5]);
            if (!address.isSiteLocalAddress() || port == 0) {
                throw new IllegalArgumentException("This code does not point to a local PC address.");
            }
            return new PairingCode(address, port, Arrays.copyOfRange(decoded, 6, 38),
                    Arrays.copyOfRange(decoded, 38, 54), legacy);
        } catch (UnknownHostException impossible) {
            throw new IllegalArgumentException("This code does not contain a PC address.");
        } finally {
            Arrays.fill(decoded, (byte) 0);
        }
    }
}
