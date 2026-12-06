package io.universaldevicedashboard.viewer;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;

import java.io.IOException;
import java.net.InetAddress;
import java.nio.ByteBuffer;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.util.Arrays;
import java.util.Base64;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

final class TrustedPcStore {
    private static final String KEY_ALIAS = "udd-trusted-pc-v1";
    private static final String ENTRY = "trusted-pc";
    private static final int IV_BYTES = 12;
    private static final int RECORD_BYTES = 70;
    private final SharedPreferences storage;

    TrustedPcStore(Context context) {
        storage = context.getSharedPreferences("trusted_viewer_pc", Context.MODE_PRIVATE);
    }

    ViewerLink load() throws GeneralSecurityException, IOException {
        String encoded = storage.getString(ENTRY, null);
        if (encoded == null) return null;
        byte[] encrypted = Base64.getDecoder().decode(encoded);
        if (encrypted.length != IV_BYTES + RECORD_BYTES + 16) throw new IOException("Invalid saved device");
        Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
        cipher.init(Cipher.DECRYPT_MODE, key(false), new GCMParameterSpec(128, encrypted, 0, IV_BYTES));
        byte[] record = cipher.doFinal(encrypted, IV_BYTES, encrypted.length - IV_BYTES);
        try {
            ByteBuffer bytes = ByteBuffer.wrap(record);
            byte[] address = new byte[4];
            byte[] fingerprint = new byte[32];
            byte[] token = new byte[32];
            bytes.get(address);
            int port = Short.toUnsignedInt(bytes.getShort());
            bytes.get(fingerprint);
            bytes.get(token);
            InetAddress ip = InetAddress.getByAddress(address);
            if (!ip.isSiteLocalAddress() || port == 0) throw new IOException("Invalid saved endpoint");
            return new ViewerLink(new PairingCode(ip, port, fingerprint, new byte[0], false), token);
        } finally {
            Arrays.fill(record, (byte) 0);
        }
    }

    void save(ViewerLink link) throws GeneralSecurityException, IOException {
        if (!link.enrolled || link.endpoint.legacy) return;
        PairingCode endpoint = link.endpoint;
        byte[] record = ByteBuffer.allocate(RECORD_BYTES)
                .put(endpoint.address.getAddress()).putShort((short) endpoint.port)
                .put(endpoint.fingerprint).put(link.token).array();
        try {
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, key(true));
            byte[] encrypted = cipher.doFinal(record);
            byte[] stored = ByteBuffer.allocate(IV_BYTES + encrypted.length).put(cipher.getIV()).put(encrypted).array();
            if (!storage.edit().putString(ENTRY, Base64.getEncoder().encodeToString(stored)).commit()) {
                throw new IOException("Could not save trusted PC");
            }
        } finally {
            Arrays.fill(record, (byte) 0);
        }
    }

    boolean forget() {
        return storage.edit().remove(ENTRY).commit();
    }

    private SecretKey key(boolean create) throws GeneralSecurityException, IOException {
        KeyStore keys = KeyStore.getInstance("AndroidKeyStore");
        keys.load(null);
        if (keys.getKey(KEY_ALIAS, null) instanceof SecretKey) return (SecretKey) keys.getKey(KEY_ALIAS, null);
        if (!create) throw new GeneralSecurityException("Saved device key unavailable");
        KeyGenerator generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        generator.init(new KeyGenParameterSpec.Builder(KEY_ALIAS, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setKeySize(256)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build());
        return generator.generateKey();
    }
}
