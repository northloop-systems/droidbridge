package android.media;

/** How the samples of a sound are stored. */
public final class AudioFormat {
    public static final int ENCODING_DEFAULT = 1;
    public static final int ENCODING_PCM_16BIT = 2;
    public static final int ENCODING_PCM_8BIT = 3;
    public static final int ENCODING_PCM_FLOAT = 4;
    public static final int CHANNEL_OUT_DEFAULT = 1;
    public static final int CHANNEL_OUT_MONO = 4;
    public static final int CHANNEL_OUT_STEREO = 12;
    /** The old numbers for one and two channels. */
    private static final int OLD_MONO = 2, OLD_STEREO = 3;
    private static final int USUAL_RATE = 48000;

    private final int encoding;
    private final int rate;
    private final int mask;
    private final int indexMask;

    private AudioFormat(int encoding, int rate, int mask, int indexMask) {
        this.encoding = encoding;
        this.rate = rate;
        this.mask = mask;
        this.indexMask = indexMask;
    }

    public int getEncoding() { return encoding; }
    public int getSampleRate() { return rate; }
    public int getChannelMask() { return mask; }
    public int getChannelIndexMask() { return indexMask; }
    public int getChannelCount() { return indexMask != 0 ? Integer.bitCount(indexMask) : ddbChannels(mask); }
    public int getFrameSizeInBytes() { return getChannelCount() * ddbSampleSize(encoding); }

    static int ddbChannels(int mask) {
        switch (mask) {
            case CHANNEL_OUT_DEFAULT: case OLD_MONO: return 1;
            case OLD_STEREO: return 2;
            default: return Integer.bitCount(mask);
        }
    }
    /** Or 0 if DroidBridge cannot play it. */
    static int ddbSampleSize(int encoding) {
        switch (encoding) {
            case ENCODING_PCM_8BIT: return 1;
            case ENCODING_DEFAULT: case ENCODING_PCM_16BIT: return 2;
            case ENCODING_PCM_FLOAT: return 4;
            default: return 0;
        }
    }

    public static class Builder {
        private int encoding = ENCODING_PCM_16BIT;
        private int rate = USUAL_RATE;
        private int mask;
        private int indexMask;

        public Builder() { }
        public Builder(AudioFormat from) {
            encoding = from.encoding;
            rate = from.rate;
            mask = from.mask;
            indexMask = from.indexMask;
        }
        public Builder setEncoding(int to) { encoding = to; return this; }
        public Builder setSampleRate(int to) {
            // Zero leaves it to Android.
            if (to < 0) throw new IllegalArgumentException("Invalid sample rate " + to);
            rate = to == 0 ? USUAL_RATE : to;
            return this;
        }
        public Builder setChannelMask(int to) { mask = to; return this; }
        public Builder setChannelIndexMask(int to) { indexMask = to; return this; }
        public AudioFormat build() { return new AudioFormat(encoding, rate, mask == 0 && indexMask == 0 ? CHANNEL_OUT_STEREO : mask, indexMask); }
    }
}
