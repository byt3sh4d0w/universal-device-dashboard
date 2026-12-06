package io.universaldevicedashboard.viewer;

import java.security.SecureRandom;
import java.net.InetAddress;
import java.util.Arrays;

final class ViewerLink {
    final PairingCode endpoint;
    final byte[] token;
    boolean enrolled;

    ViewerLink(PairingCode endpoint) {
        this.endpoint = endpoint;
        token = new byte[32];
        new SecureRandom().nextBytes(token);
    }

    ViewerLink(PairingCode endpoint, byte[] token) {
        this.endpoint = endpoint;
        this.token = token;
        enrolled = true;
    }

    void confirmEnrollment() {
        enrolled = true;
        Arrays.fill(endpoint.secret, (byte) 0);
    }

    ViewerLink at(InetAddress address, int port) {
        return new ViewerLink(new PairingCode(address, port, endpoint.fingerprint, new byte[0], false), token);
    }

    String fingerprintPrefix() {
        StringBuilder prefix = new StringBuilder(16);
        for (int index = 0; index < 8; index++) {
            int value = Byte.toUnsignedInt(endpoint.fingerprint[index]);
            prefix.append(Character.forDigit(value >>> 4, 16)).append(Character.forDigit(value & 15, 16));
        }
        return prefix.toString();
    }
}
