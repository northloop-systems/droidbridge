package android.security.keystore;

import java.security.spec.AlgorithmParameterSpec;

/** Keeps what an app asks for. There is no key store that would use it. */
public final class KeyGenParameterSpec implements AlgorithmParameterSpec {
    private final String keystoreAlias;
    private final int purposes;

    private KeyGenParameterSpec(String keystoreAlias, int purposes) {
        this.keystoreAlias = keystoreAlias;
        this.purposes = purposes;
    }

    public String getKeystoreAlias() {
        return keystoreAlias;
    }

    public int getPurposes() {
        return purposes;
    }

    public static final class Builder {
        private final String keystoreAlias;
        private final int purposes;

        public Builder(String keystoreAlias, int purposes) {
            this.keystoreAlias = keystoreAlias;
            this.purposes = purposes;
        }

        public Builder setBlockModes(String... blockModes) {
            return this;
        }

        public Builder setEncryptionPaddings(String... paddings) {
            return this;
        }

        public Builder setDigests(String... digests) {
            return this;
        }

        public Builder setKeySize(int keySize) {
            return this;
        }

        public Builder setRandomizedEncryptionRequired(boolean required) {
            return this;
        }

        public Builder setUserAuthenticationRequired(boolean required) {
            return this;
        }

        public KeyGenParameterSpec build() {
            return new KeyGenParameterSpec(keystoreAlias, purposes);
        }
    }
}
