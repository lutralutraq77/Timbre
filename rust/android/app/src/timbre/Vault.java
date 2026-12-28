package timbre;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.util.Arrays;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/** Keeps the Last.fm account, encrypted with a key that never leaves the phone. Where and how today's Timbre does it, so its account can be read. */
final class Vault {
    private static final String KEY = "timbre-desktop-connections";

    private static SharedPreferences place(Context context) { return context.getSharedPreferences("desktop-connections", 0); }

    private static SecretKey key() throws GeneralSecurityException, java.io.IOException {
        KeyStore store = KeyStore.getInstance("AndroidKeyStore");
        store.load(null);
        SecretKey key = (SecretKey) store.getKey(KEY, null);
        if (key != null) return key;
        KeyGenerator maker = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        maker.init(new KeyGenParameterSpec.Builder(KEY, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build());
        return maker.generateKey();
    }

    /** Empty if there is none, or if it can't be read any more */
    static String open(Context context) {
        String kept = place(context).getString("encrypted", null);
        if (kept == null) return "";
        try {
            byte[] bytes = Base64.decode(kept, Base64.NO_WRAP);
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.DECRYPT_MODE, key(), new GCMParameterSpec(128, Arrays.copyOf(bytes, 12)));
            return new String(cipher.doFinal(bytes, 12, bytes.length - 12), StandardCharsets.UTF_8);
        } catch (GeneralSecurityException | java.io.IOException | RuntimeException e) {
            Core.note("the Last.fm account could not be read: " + e.getClass().getSimpleName());
            return "";
        }
    }

    static void keep(Context context, String account) throws GeneralSecurityException, java.io.IOException {
        Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
        cipher.init(Cipher.ENCRYPT_MODE, key());
        byte[] start = cipher.getIV(), rest = cipher.doFinal(account.getBytes(StandardCharsets.UTF_8));
        byte[] all = Arrays.copyOf(start, start.length + rest.length);
        System.arraycopy(rest, 0, all, start.length, rest.length);
        place(context).edit().putString("encrypted", Base64.encodeToString(all, Base64.NO_WRAP)).apply();
    }

    static void forget(Context context) { place(context).edit().clear().apply(); }
}
