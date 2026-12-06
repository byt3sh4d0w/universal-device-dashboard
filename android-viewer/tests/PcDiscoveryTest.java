package io.universaldevicedashboard.viewer;

import java.net.InetAddress;

public final class PcDiscoveryTest {
    public static void main(String[] args) throws Exception {
        String name = "udd-00bcdef012345678";
        InetAddress lan = InetAddress.getByAddress(new byte[]{(byte) 192, (byte) 168, 1, 40});
        PcDiscovery.Pc candidate = PcDiscovery.candidate(name, lan, 7451);
        if (candidate == null || !candidate.address.equals("192.168.1.40") || candidate.port != 7451
                || !candidate.fingerprintPrefix.equals("00bcdef012345678")) {
            throw new AssertionError("Valid discovery endpoint did not round-trip");
        }
        for (String invalid : new String[]{null, "udd-00bcdef01234567", "udd-00bcdeF012345678",
                "udd-00bcdef012345678-2", "udd-00bcdef01234567.", "PC-00bcdef012345678"}) {
            rejected(invalid, lan, 7451);
        }
        for (InetAddress invalid : new InetAddress[]{null, InetAddress.getByAddress(new byte[]{8, 8, 8, 8}),
                InetAddress.getByAddress(new byte[]{127, 0, 0, 1}), InetAddress.getByAddress(new byte[16])}) {
            rejected(name, invalid, 7451);
        }
        for (int invalid : new int[]{-1, 0, 65536}) rejected(name, lan, invalid);
        System.out.println("Discovery endpoint round trip and 13 rejection cases passed.");
    }

    private static void rejected(String name, InetAddress address, int port) {
        if (PcDiscovery.candidate(name, address, port) != null) {
            throw new AssertionError("Invalid discovery endpoint accepted");
        }
    }
}
