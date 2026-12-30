package android.media;

/** What a sound is for. DroidBridge plays all alike. */
public final class AudioAttributes {
    private final int usage;
    private final int contentType;
    private final int flags;

    private AudioAttributes(Builder from) {
        usage = from.usage;
        contentType = from.contentType;
        flags = from.flags;
    }

    public int getUsage() { return usage; }
    public int getContentType() { return contentType; }
    public int getFlags() { return flags; }

    public static class Builder {
        private int usage;
        private int contentType;
        private int flags;

        public Builder() { }
        public Builder(AudioAttributes from) {
            usage = from.usage;
            contentType = from.contentType;
            flags = from.flags;
        }
        public Builder setUsage(int to) { usage = to; return this; }
        public Builder setContentType(int to) { contentType = to; return this; }
        public Builder setFlags(int more) { flags |= more; return this; }
        public AudioAttributes build() { return new AudioAttributes(this); }
    }
}
