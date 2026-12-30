package ddb.runtime;

import android.security.keystore.KeyGenParameterSpec;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.InvalidAlgorithmParameterException;
import java.security.Key;
import java.security.KeyStore;
import java.security.KeyStoreException;
import java.security.KeyStoreSpi;
import java.security.Provider;
import java.security.ProviderException;
import java.security.SecureRandom;
import java.security.Security;
import java.security.cert.Certificate;
import java.security.spec.AlgorithmParameterSpec;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Date;
import java.util.Enumeration;
import java.util.List;
import javax.crypto.KeyGeneratorSpi;
import javax.crypto.SecretKey;
import javax.crypto.spec.SecretKeySpec;

/**
 * Android's key store, in which an app keeps the keys for what it encrypts. A phone hides them from
 * the app itself; here they are files next to the app's own. It has no pairs of keys yet.
 */
public final class KeyVault extends Provider {
    private static final long serialVersionUID = 1;
    static final String NAME = "AndroidKeyStore";
    private static final String FOLDER = "keystore";
    /** The kinds of keys, and their usual sizes in bits. */
    private static final String[] KINDS = {"AES", "HmacSHA1", "HmacSHA224", "HmacSHA256", "HmacSHA384", "HmacSHA512"};
    private static final int[] SIZES = {128, 160, 224, 256, 384, 512};
    private static final int LONGEST = 1024;

    private static AppStorage storage;

    private KeyVault() {
        super(NAME, "1.0", "DroidBridge's key store");
        put("KeyStore." + NAME, Store.class.getName());
        for (String kind : KINDS) put("KeyGenerator." + kind, Generator.class.getName() + "$" + kind);
    }

    /** From now on, apps find the keys in this storage. */
    static void open(AppStorage in) {
        synchronized (KeyVault.class) { storage = in; }
        Security.removeProvider(NAME);
        Security.addProvider(new KeyVault());
    }

    private static Path folder() throws IOException { return storage.folder(FOLDER); }
    /** A name can be anything, so the file is called by its bytes. */
    private static String file(String alias) {
        StringBuilder name = new StringBuilder();
        for (byte each : alias.getBytes(StandardCharsets.UTF_8)) name.append(String.format("%02x", each));
        return name.toString();
    }
    private static String alias(String file) {
        byte[] bytes = new byte[file.length() / 2];
        for (int i = 0; i < bytes.length; i++) bytes[i] = (byte) Integer.parseInt(file.substring(2 * i, 2 * i + 2), 16);
        return new String(bytes, StandardCharsets.UTF_8);
    }

    private static synchronized boolean has(String alias) {
        try {
            return AppStorage.exists(folder().resolve(file(alias)));
        } catch (IOException failure) {
            throw new ProviderException(failure);
        }
    }
    private static synchronized SecretKey read(String alias) {
        if (!has(alias)) return null;
        try (DataInputStream in = new DataInputStream(Files.newInputStream(folder().resolve(file(alias))))) {
            String kind = in.readUTF();
            int size = in.readInt();
            if (size <= 0 || size > LONGEST) throw new IOException("a broken key");
            byte[] key = new byte[size];
            in.readFully(key);
            return new SecretKeySpec(key, kind);
        } catch (IOException failure) {
            throw new ProviderException(failure);
        }
    }
    private static synchronized void write(String alias, SecretKey key) {
        byte[] bytes = key.getEncoded();
        try (AtomicOutput file = new AtomicOutput(storage, FOLDER, file(alias))) {
            DataOutputStream out = new DataOutputStream(file);
            out.writeUTF(key.getAlgorithm());
            out.writeInt(bytes.length);
            out.write(bytes);
        } catch (IOException failure) {
            throw new ProviderException(failure);
        }
    }
    private static synchronized List<String> aliases() {
        List<String> all = new ArrayList<>();
        // Not those that are being written.
        try (DirectoryStream<Path> files = Files.newDirectoryStream(folder(), "[0-9a-f]*")) {
            for (Path each : files) all.add(alias(each.getFileName().toString()));
        } catch (IOException failure) {
            throw new ProviderException(failure);
        }
        return all;
    }

    /** What `KeyStore` uses. A key needs no password, as on Android. */
    public static final class Store extends KeyStoreSpi {
        @Override public void engineLoad(InputStream from, char[] password) {
            if (from != null || password != null) throw new IllegalArgumentException(NAME + " has no file and no password");
        }
        @Override public void engineStore(OutputStream to, char[] password) { throw new UnsupportedOperationException("Can not serialize " + NAME + " to OutputStream"); }

        @Override public Key engineGetKey(String alias, char[] password) { return read(alias); }
        @Override public KeyStore.Entry engineGetEntry(String alias, KeyStore.ProtectionParameter with) {
            SecretKey key = read(alias);
            return key == null ? null : new KeyStore.SecretKeyEntry(key);
        }
        @Override public void engineSetKeyEntry(String alias, Key key, char[] password, Certificate[] chain) throws KeyStoreException {
            if (!(key instanceof SecretKey) || key.getEncoded() == null) throw new KeyStoreException("DDB cannot keep keys of the kind " + key.getAlgorithm());
            write(alias, (SecretKey) key);
        }
        @Override public void engineSetEntry(String alias, KeyStore.Entry entry, KeyStore.ProtectionParameter with) throws KeyStoreException {
            if (!(entry instanceof KeyStore.SecretKeyEntry)) throw new KeyStoreException("DDB cannot keep such an entry");
            engineSetKeyEntry(alias, ((KeyStore.SecretKeyEntry) entry).getSecretKey(), null, null);
        }
        @Override public void engineDeleteEntry(String alias) throws KeyStoreException {
            try {
                Files.deleteIfExists(folder().resolve(file(alias)));
            } catch (IOException failure) {
                throw new KeyStoreException(failure);
            }
        }

        @Override public Enumeration<String> engineAliases() { return Collections.enumeration(aliases()); }
        @Override public int engineSize() { return aliases().size(); }
        @Override public boolean engineContainsAlias(String alias) { return has(alias); }
        @Override public boolean engineIsKeyEntry(String alias) { return has(alias); }
        @Override public Date engineGetCreationDate(String alias) {
            try {
                return has(alias) ? new Date(Files.getLastModifiedTime(folder().resolve(file(alias))).toMillis()) : null;
            } catch (IOException failure) {
                throw new ProviderException(failure);
            }
        }

        @Override public boolean engineIsCertificateEntry(String alias) { return false; }
        @Override public Certificate engineGetCertificate(String alias) { return null; }
        @Override public Certificate[] engineGetCertificateChain(String alias) { return null; }
        @Override public String engineGetCertificateAlias(Certificate certificate) { return null; }
        @Override public void engineSetCertificateEntry(String alias, Certificate certificate) throws KeyStoreException { throw new KeyStoreException("DDB cannot keep certificates"); }
        @Override public void engineSetKeyEntry(String alias, byte[] key, Certificate[] chain) throws KeyStoreException { throw new KeyStoreException("Operation not supported because key encoding is unknown"); }
    }

    /** What `KeyGenerator` uses. A new key is in the store at once. */
    public abstract static class Generator extends KeyGeneratorSpi {
        private final String kind = getClass().getSimpleName();
        private KeyGenParameterSpec wanted;
        private SecureRandom random;

        @Override protected void engineInit(SecureRandom with) { throw new UnsupportedOperationException("Cannot initialize without a KeyGenParameterSpec"); }
        @Override protected void engineInit(int size, SecureRandom with) { engineInit(with); }
        @Override protected void engineInit(AlgorithmParameterSpec how, SecureRandom with) throws InvalidAlgorithmParameterException {
            if (!(how instanceof KeyGenParameterSpec)) throw new InvalidAlgorithmParameterException("Must be initialized with a KeyGenParameterSpec");
            KeyGenParameterSpec spec = (KeyGenParameterSpec) how;
            int size = size(spec);
            boolean right = kind.equals("AES") ? size == 128 || size == 192 || size == 256 : size >= 64 && size <= LONGEST && size % 8 == 0;
            if (!right) throw new InvalidAlgorithmParameterException("Unsupported key size: " + size);
            wanted = spec;
            random = with == null ? new SecureRandom() : with;
        }
        private int size(KeyGenParameterSpec of) { return of.getKeySize() == -1 ? SIZES[java.util.Arrays.asList(KINDS).indexOf(kind)] : of.getKeySize(); }
        @Override protected SecretKey engineGenerateKey() {
            if (wanted == null) throw new IllegalStateException("Not initialized");
            byte[] bytes = new byte[size(wanted) / 8];
            random.nextBytes(bytes);
            SecretKey key = new SecretKeySpec(bytes, kind);
            write(wanted.getKeystoreAlias(), key);
            return key;
        }

        public static final class AES extends Generator { }
        public static final class HmacSHA1 extends Generator { }
        public static final class HmacSHA224 extends Generator { }
        public static final class HmacSHA256 extends Generator { }
        public static final class HmacSHA384 extends Generator { }
        public static final class HmacSHA512 extends Generator { }
    }
}
