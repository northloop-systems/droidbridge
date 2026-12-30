package ddb.runtime;

import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import ddb.testing.Check;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.InvalidAlgorithmParameterException;
import java.security.Key;
import java.security.KeyStore;
import java.security.KeyStoreException;
import java.security.ProviderException;
import java.util.Collections;
import java.util.List;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.Mac;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;
import javax.crypto.spec.SecretKeySpec;

final class KeyVaultTest {
    private static final String NAME = "AndroidKeyStore";
    private static final int BOTH = KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT;

    /** Each test has another app. */
    private static AppStorage storage(String test) {
        System.setProperty("ddb.dataRoot", System.getProperty("ddb.testData") + "/vault");
        AppStorage storage = new AppStorage("vault." + test);
        KeyVault.open(storage);
        return storage;
    }
    private static KeyStore store() throws Exception {
        KeyStore store = KeyStore.getInstance(NAME);
        store.load(null);
        return store;
    }
    private static SecretKey make(String kind, KeyGenParameterSpec how) throws Exception {
        KeyGenerator generator = KeyGenerator.getInstance(kind, NAME);
        generator.init(how);
        return generator.generateKey();
    }

    static void aKeyOutlivesTheApp() throws Exception {
        byte[] secret = "a secret".getBytes(StandardCharsets.UTF_8), hidden, start;
        try (AppStorage first = storage("lives")) {
            Check.equal(false, store().containsAlias("_master key_/ä"));
            make("AES", new KeyGenParameterSpec.Builder("_master key_/ä", BOTH).setBlockModes("GCM").setEncryptionPaddings("NoPadding").setKeySize(256).build());
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, store().getKey("_master key_/ä", null));
            hidden = cipher.doFinal(secret);
            start = cipher.getIV();
        }
        try (AppStorage second = storage("lives")) {
            Key key = ((KeyStore.SecretKeyEntry) store().getEntry("_master key_/ä", null)).getSecretKey();
            Check.equal(32, key.getEncoded().length);
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(128, start));
            Check.equal(secret, cipher.doFinal(hidden));
        }
    }

    static void listsAndDeletes() throws Exception {
        try (AppStorage app = storage("lists")) {
            KeyStore store = store();
            Check.equal(0, store.size());
            store.setKeyEntry("one", new SecretKeySpec(new byte[] {1, 2}, "HmacSHA256"), null, null);
            store.setEntry("two", new KeyStore.SecretKeyEntry(new SecretKeySpec(new byte[16], "AES")), null);
            List<String> names = Collections.list(store.aliases());
            Collections.sort(names);
            Check.equal(List.of("one", "two"), names);
            Check.that(store.isKeyEntry("one") && !store.isCertificateEntry("one"), "it is a key");
            Check.that(Math.abs(store.getCreationDate("one").getTime() - System.currentTimeMillis()) < 60_000, "it was made just now");
            Check.equal("HmacSHA256", store.getKey("one", null).getAlgorithm());
            store.deleteEntry("one");
            store.deleteEntry("one");
            Check.equal(1, store.size());
            Check.equal(null, store.getKey("one", null));
            Check.equal(null, store.getEntry("one", null));
            Check.equal(null, store.getCreationDate("one"));
        }
    }

    static void makesKeysOfTheUsualSize() throws Exception {
        try (AppStorage app = storage("sizes")) {
            Check.equal(16, make("AES", new KeyGenParameterSpec.Builder("a", BOTH).build()).getEncoded().length);
            SecretKey sign = make("HmacSHA256", new KeyGenParameterSpec.Builder("b", KeyProperties.PURPOSE_SIGN).build());
            Check.equal(32, sign.getEncoded().length);
            Mac mac = Mac.getInstance("HmacSHA256");
            mac.init(sign);
            Check.equal(32, mac.doFinal(new byte[3]).length);
        }
    }

    static void refusesWhatItCannotDo() throws Exception {
        try (AppStorage app = storage("refuses")) {
            KeyStore store = store();
            Check.fails(InvalidAlgorithmParameterException.class, "size: 100", () -> make("AES", new KeyGenParameterSpec.Builder("a", BOTH).setKeySize(100).build()));
            Check.fails(InvalidAlgorithmParameterException.class, "KeyGenParameterSpec", () -> KeyGenerator.getInstance("AES", NAME).init(new GCMParameterSpec(128, new byte[12])));
            Check.fails(UnsupportedOperationException.class, "KeyGenParameterSpec", () -> KeyGenerator.getInstance("AES", NAME).init(256));
            Check.fails(IllegalStateException.class, "initialized", () -> KeyGenerator.getInstance("AES", NAME).generateKey());
            Check.fails(IllegalArgumentException.class, "no password", () -> KeyStore.getInstance(NAME).load(null, new char[1]));
            Check.fails(UnsupportedOperationException.class, "serialize", () -> store.store(null, null));
            Check.fails(KeyStoreException.class, "certificates", () -> store.setCertificateEntry("a", null));
            Check.fails(KeyStoreException.class, "encoding", () -> store.setKeyEntry("a", new byte[1], null));
            Check.fails(KeyStoreException.class, "entry", () -> store.setEntry("a", new KeyStore.Entry() { }, null));
            Check.equal(null, store.getCertificate("a"));
            Check.equal(0, store.size());
        }
    }

    static void noticesABrokenFile() throws Exception {
        try (AppStorage app = storage("broken")) {
            make("AES", new KeyGenParameterSpec.Builder("a", BOTH).build());
            Path file = app.folder("keystore").resolve("61");
            byte[] all = Files.readAllBytes(file);
            all[5] = -1;
            Files.write(file, all);
            Check.fails(ProviderException.class, "broken", () -> store().getKey("a", null));
        }
    }

    static void keepsWhatWasAsked() {
        KeyGenParameterSpec.Builder builder = new KeyGenParameterSpec.Builder("a", BOTH).setKeySize(256).setBlockModes("GCM", "CBC").setEncryptionPaddings("NoPadding")
                .setSignaturePaddings("PSS").setRandomizedEncryptionRequired(false).setUserAuthenticationRequired(true).setUserAuthenticationValidityDurationSeconds(5).setIsStrongBoxBacked(true);
        KeyGenParameterSpec made = builder.build();
        builder.setKeySize(128).setDigests("SHA-256");
        Check.equal("a 3 256 2 1 1", made.getKeystoreAlias() + " " + made.getPurposes() + " " + made.getKeySize() + " " + made.getBlockModes().length + " "
                + made.getEncryptionPaddings().length + " " + made.getSignaturePaddings().length);
        Check.that(!made.isRandomizedEncryptionRequired() && made.isUserAuthenticationRequired() && made.isStrongBoxBacked() && !made.isDigestsSpecified(), "it stays as built");
        Check.equal(5, made.getUserAuthenticationValidityDurationSeconds());
        Check.fails(IllegalStateException.class, "not specified", made::getDigests);
        Check.equal(new String[] {"SHA-256"}, builder.build().getDigests());
        Check.fails(IllegalArgumentException.class, "empty", () -> new KeyGenParameterSpec.Builder("", BOTH));
        Check.fails(IllegalArgumentException.class, "keySize", () -> builder.setKeySize(-2));
    }
}
