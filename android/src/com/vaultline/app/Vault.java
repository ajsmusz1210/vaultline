package com.vaultline.app;

import android.content.Context;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.security.KeyStore;
import java.security.SecureRandom;
import java.util.Arrays;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/** The key the engine locks its files with. It is itself locked by a key that never leaves Android's key store. */
final class Vault {
    private static final String NAME = "vaultline";

    static String key(Context c) throws Exception {
        File f = new File(c.getFilesDir(), "key.bin");
        byte[] k = null;
        if (f.exists()) {
            try {
                byte[] b = read(f);
                Cipher x = Cipher.getInstance("AES/GCM/NoPadding");
                x.init(Cipher.DECRYPT_MODE, master(), new GCMParameterSpec(128, Arrays.copyOf(b, 12)));
                k = x.doFinal(b, 12, b.length - 12);
            } catch (Exception e) {
                // Android dropped the key, for example after a restore. The player signs in again.
                k = null;
            }
        }
        if (k == null || k.length != 32) {
            k = new byte[32];
            new SecureRandom().nextBytes(k);
            Cipher x = Cipher.getInstance("AES/GCM/NoPadding");
            try {
                x.init(Cipher.ENCRYPT_MODE, master());
            } catch (Exception e) {
                KeyStore s = KeyStore.getInstance("AndroidKeyStore");
                s.load(null);
                s.deleteEntry(NAME);
                x.init(Cipher.ENCRYPT_MODE, master());
            }
            byte[] e = x.doFinal(k), iv = x.getIV();
            byte[] all = Arrays.copyOf(iv, iv.length + e.length);
            System.arraycopy(e, 0, all, iv.length, e.length);
            File t = new File(c.getFilesDir(), "key.tmp");
            try (FileOutputStream o = new FileOutputStream(t)) {
                o.write(all);
                o.getFD().sync();
            }
            if (!t.renameTo(f)) throw new IOException("The file key couldn't be saved.");
        }
        return hex(k);
    }

    private static SecretKey master() throws Exception {
        KeyStore s = KeyStore.getInstance("AndroidKeyStore");
        s.load(null);
        SecretKey k = (SecretKey) s.getKey(NAME, null);
        if (k != null) return k;
        KeyGenerator g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        g.init(new KeyGenParameterSpec.Builder(NAME, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).setKeySize(256).build());
        return g.generateKey();
    }

    private static byte[] read(File f) throws IOException {
        byte[] b = new byte[(int) f.length()];
        try (FileInputStream i = new FileInputStream(f)) {
            int n = 0, r;
            while (n < b.length && (r = i.read(b, n, b.length - n)) > 0) n += r;
        }
        return b;
    }

    static String hex(byte[] b) {
        StringBuilder s = new StringBuilder();
        for (byte x : b) s.append(Character.forDigit((x >> 4) & 15, 16)).append(Character.forDigit(x & 15, 16));
        return s.toString();
    }
}
