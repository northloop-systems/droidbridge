package android.security.keystore;

import java.security.spec.AlgorithmParameterSpec;

/** What an app wants of a new key. DroidBridge's key store does not enforce the rules for its use. */
public final class KeyGenParameterSpec implements AlgorithmParameterSpec {
    private final Builder from;

    private KeyGenParameterSpec(Builder from) { this.from = from; }

    public String getKeystoreAlias() { return from.alias; }
    public int getPurposes() { return from.purposes; }
    /** Or -1 if the app leaves it to the store. */
    public int getKeySize() { return from.keySize; }
    public String[] getBlockModes() { return from.blockModes.clone(); }
    public String[] getEncryptionPaddings() { return from.encryptionPaddings.clone(); }
    public String[] getSignaturePaddings() { return from.signaturePaddings.clone(); }
    public String[] getDigests() {
        if (!isDigestsSpecified()) throw new IllegalStateException("Digests not specified");
        return from.digests.clone();
    }
    public boolean isDigestsSpecified() { return from.digests != null; }
    public boolean isRandomizedEncryptionRequired() { return from.randomized; }
    public boolean isUserAuthenticationRequired() { return from.authentication; }
    public int getUserAuthenticationValidityDurationSeconds() { return from.authenticationSeconds; }
    public boolean isStrongBoxBacked() { return from.strongBox; }

    public static final class Builder {
        private static final String[] NONE = {};

        private final String alias;
        private final int purposes;
        private int keySize = -1;
        private String[] blockModes = NONE;
        private String[] encryptionPaddings = NONE;
        private String[] signaturePaddings = NONE;
        private String[] digests;
        private boolean randomized = true;
        private boolean authentication;
        private int authenticationSeconds;
        private boolean strongBox;

        public Builder(String keystoreAlias, int purposes) {
            if (keystoreAlias == null) throw new NullPointerException("keystoreAlias == null");
            if (keystoreAlias.isEmpty()) throw new IllegalArgumentException("keystoreAlias must not be empty");
            alias = keystoreAlias;
            this.purposes = purposes;
        }
        /** So that what was built stays as it is. */
        private Builder(Builder other) {
            alias = other.alias;
            purposes = other.purposes;
            keySize = other.keySize;
            blockModes = other.blockModes;
            encryptionPaddings = other.encryptionPaddings;
            signaturePaddings = other.signaturePaddings;
            digests = other.digests;
            randomized = other.randomized;
            authentication = other.authentication;
            authenticationSeconds = other.authenticationSeconds;
            strongBox = other.strongBox;
        }

        public Builder setKeySize(int to) {
            if (to < 0) throw new IllegalArgumentException("keySize < 0");
            keySize = to;
            return this;
        }
        public Builder setBlockModes(String... to) { blockModes = to.clone(); return this; }
        public Builder setEncryptionPaddings(String... to) { encryptionPaddings = to.clone(); return this; }
        public Builder setSignaturePaddings(String... to) { signaturePaddings = to.clone(); return this; }
        public Builder setDigests(String... to) { digests = to.clone(); return this; }
        public Builder setRandomizedEncryptionRequired(boolean to) { randomized = to; return this; }
        public Builder setUserAuthenticationRequired(boolean to) { authentication = to; return this; }
        public Builder setUserAuthenticationValidityDurationSeconds(int to) { authenticationSeconds = to; return this; }
        public Builder setIsStrongBoxBacked(boolean to) { strongBox = to; return this; }
        public KeyGenParameterSpec build() { return new KeyGenParameterSpec(new Builder(this)); }
    }
}
