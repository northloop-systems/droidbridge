package android.media;

import ddb.runtime.Sound;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

/** Plays the samples that an app writes to it. Sounds that are stored once and then repeated do not work yet. */
public class AudioTrack {
    public static final int ERROR = -1;
    public static final int ERROR_BAD_VALUE = -2;
    public static final int ERROR_INVALID_OPERATION = -3;
    public static final int MODE_STREAM = 1;
    public static final int PLAYSTATE_STOPPED = 1;
    public static final int PLAYSTATE_PAUSED = 2;
    public static final int PLAYSTATE_PLAYING = 3;
    public static final int STATE_UNINITIALIZED = 0;
    public static final int STATE_INITIALIZED = 1;
    public static final int WRITE_BLOCKING = 0;
    public static final int WRITE_NON_BLOCKING = 1;
    private static final int LOWEST_RATE = 8000, HIGHEST_RATE = 192_000, MOST_CHANNELS = 8;
    /** Samples per channel in the smallest buffer are this part of a second. */
    private static final int SMALLEST_PER_SECOND = 25;

    /** With less than this waiting, there is room for a block that must not wait. */
    private static final long QUEUE_NANOS = 20_000_000;

    private final AudioFormat format;
    private final int bufferSize;
    private final int sampleSize;
    /** What is written before it plays, up to the size of the buffer. */
    private final ByteBuffer early;
    /** When all that was handed over has been heard, about. Used with the lock of `early`. */
    private long until = System.nanoTime();
    private int state = STATE_UNINITIALIZED;
    private int playing = PLAYSTATE_STOPPED;
    private int frames;
    private float volume = 1;

    public AudioTrack(int stream, int rate, int channels, int encoding, int bufferSize, int mode) { this(stream, rate, channels, encoding, bufferSize, mode, 0); }
    public AudioTrack(int stream, int rate, int channels, int encoding, int bufferSize, int mode, int session) {
        this((AudioAttributes) null, new AudioFormat.Builder().setSampleRate(rate).setChannelMask(channels).setEncoding(encoding).build(), bufferSize, mode, session);
    }
    public AudioTrack(AudioAttributes attributes, AudioFormat format, int bufferSize, int mode, int session) {
        if (getMinBufferSize(format) < 0) throw new IllegalArgumentException("DDB cannot play sound of this kind");
        if (bufferSize <= 0) throw new IllegalArgumentException("Invalid audio buffer size " + bufferSize);
        this.format = format;
        this.bufferSize = bufferSize;
        sampleSize = AudioFormat.ddbSampleSize(format.getEncoding());
        early = ByteBuffer.allocate(bufferSize).order(ByteOrder.nativeOrder());
        if (mode != MODE_STREAM) System.err.println("DDB cannot play stored sounds yet");
        else if (Sound.ready()) state = STATE_INITIALIZED;
    }

    public static int getMinBufferSize(int rate, int channels, int encoding) {
        return rate <= 0 ? ERROR_BAD_VALUE : getMinBufferSize(new AudioFormat.Builder().setSampleRate(rate).setChannelMask(channels).setEncoding(encoding).build());
    }
    private static int getMinBufferSize(AudioFormat of) {
        int rate = of.getSampleRate(), count = of.getChannelCount();
        boolean possible = of.getFrameSizeInBytes() > 0 && rate >= LOWEST_RATE && rate <= HIGHEST_RATE && count <= MOST_CHANNELS;
        return possible ? rate / SMALLEST_PER_SECOND * of.getFrameSizeInBytes() : ERROR_BAD_VALUE;
    }

    public synchronized int getState() { return state; }
    public synchronized int getPlayState() { return playing; }
    public int getSampleRate() { return format.getSampleRate(); }
    public int getPlaybackRate() { return format.getSampleRate(); }
    public int getChannelCount() { return format.getChannelCount(); }
    public int getChannelConfiguration() { return format.getChannelMask(); }
    public int getAudioFormat() { return format.getEncoding(); }
    public AudioFormat getFormat() { return format; }
    public int getBufferSizeInFrames() { return bufferSize / format.getFrameSizeInBytes(); }
    public int getBufferCapacityInFrames() { return getBufferSizeInFrames(); }
    /** As the queue behind this is short, all that was handed over counts as heard. */
    public synchronized int getPlaybackHeadPosition() { return frames; }

    public void play() {
        synchronized (this) {
            require();
            playing = PLAYSTATE_PLAYING;
        }
        synchronized (early) { sendEarly(); }
    }
    private void sendEarly() {
        early.flip();
        send(early, early.remaining(), true);
        early.compact();
    }
    public synchronized void pause() {
        require();
        if (playing == PLAYSTATE_PLAYING) playing = PLAYSTATE_PAUSED;
    }
    public void stop() {
        synchronized (this) {
            require();
            playing = PLAYSTATE_STOPPED;
            frames = 0;
        }
    }
    public void flush() {
        if (getPlayState() == PLAYSTATE_PLAYING) return;
        synchronized (early) { early.clear(); }
        synchronized (this) { frames = 0; }
    }
    public synchronized void release() {
        state = STATE_UNINITIALIZED;
        playing = PLAYSTATE_STOPPED;
    }
    private void require() {
        if (state != STATE_INITIALIZED) throw new IllegalStateException("the AudioTrack is not initialized");
    }

    public synchronized int setVolume(float to) {
        if (state != STATE_INITIALIZED) return ERROR_INVALID_OPERATION;
        volume = Float.isNaN(to) ? volume : Math.max(0, Math.min(1, to));
        return 0;
    }
    /** Both ears hear the louder one, as few apps still use this. */
    public int setStereoVolume(float left, float right) { return setVolume(Math.max(left, right)); }

    public int write(byte[] from, int at, int count) { return write(from, at, count, WRITE_BLOCKING); }
    public int write(byte[] from, int at, int count, int how) {
        if (outside(from.length, at, count)) return ERROR_BAD_VALUE;
        return write(ByteBuffer.wrap(from, at, count).slice().order(ByteOrder.nativeOrder()), count, how);
    }
    public int write(short[] from, int at, int count) { return write(from, at, count, WRITE_BLOCKING); }
    public int write(short[] from, int at, int count, int how) {
        if (outside(from.length, at, count) || sampleSize != Short.BYTES) return ERROR_BAD_VALUE;
        ByteBuffer bytes = ByteBuffer.allocate(count * Short.BYTES).order(ByteOrder.nativeOrder());
        bytes.asShortBuffer().put(from, at, count);
        return samples(write(bytes, bytes.capacity(), how));
    }
    public int write(float[] from, int at, int count, int how) {
        if (outside(from.length, at, count) || sampleSize != Float.BYTES) return ERROR_BAD_VALUE;
        ByteBuffer bytes = ByteBuffer.allocate(count * Float.BYTES).order(ByteOrder.nativeOrder());
        bytes.asFloatBuffer().put(from, at, count);
        return samples(write(bytes, bytes.capacity(), how));
    }
    private int samples(int bytes) { return bytes < 0 ? bytes : bytes / sampleSize; }
    private static boolean outside(int length, int at, int count) { return at < 0 || count < 0 || count > length - at; }

    /** Returns how many bytes it took. Fewer than given if it does not play, or stops meanwhile. */
    public int write(ByteBuffer from, int count, int how) {
        if (count < 0 || count > from.remaining()) return ERROR_BAD_VALUE;
        if (getState() != STATE_INITIALIZED) return ERROR_INVALID_OPERATION;
        int whole = count - count % format.getFrameSizeInBytes();
        ByteBuffer part = from.duplicate().order(ByteOrder.nativeOrder());
        int taken;
        synchronized (early) {
            if (getPlayState() == PLAYSTATE_PLAYING) {
                if (early.position() > 0) sendEarly();
                taken = send(part, whole, how == WRITE_BLOCKING);
            } else {
                taken = Math.min(whole, early.remaining() - early.remaining() % format.getFrameSizeInBytes());
                part.limit(part.position() + taken);
                early.put(part);
            }
        }
        from.position(from.position() + taken);
        return taken;
    }

    private int send(ByteBuffer from, int count, boolean wait) {
        int channels = format.getChannelCount(), start = from.position(), end = start + count;
        while (from.position() < end) {
            float loudness;
            if (!wait && until - System.nanoTime() > QUEUE_NANOS) break;
            synchronized (this) {
                if (playing != PLAYSTATE_PLAYING) break;
                loudness = volume;
            }
            int samples = Math.min(Sound.LONGEST / channels * channels, (end - from.position()) / sampleSize);
            short[] block = new short[samples];
            for (int i = 0; i < samples; i++) block[i] = sample(from, loudness);
            if (!Sound.play(format.getSampleRate(), channels, block)) {
                from.position(from.position() - samples * sampleSize);
                break;
            }
            synchronized (this) { frames += samples / channels; }
            until = Math.max(until, System.nanoTime()) + samples / channels * 1_000_000_000L / format.getSampleRate();
        }
        return from.position() - start;
    }
    private short sample(ByteBuffer from, float loudness) {
        float value;
        switch (sampleSize) {
            case 1: value = (from.get() & 0xff) * 256 - 32768; break;
            case Short.BYTES: value = from.getShort(); break;
            default: value = from.getFloat() * 32768;
        }
        return (short) Math.max(Short.MIN_VALUE, Math.min(Short.MAX_VALUE, value * loudness));
    }

    public static class Builder {
        private AudioAttributes attributes;
        private AudioFormat format = new AudioFormat.Builder().build();
        private int bufferSize;
        private int mode = MODE_STREAM;

        public Builder setAudioAttributes(AudioAttributes to) { attributes = to; return this; }
        public Builder setAudioFormat(AudioFormat to) { format = to; return this; }
        public Builder setBufferSizeInBytes(int to) {
            if (to <= 0) throw new IllegalArgumentException("Invalid buffer size " + to);
            bufferSize = to;
            return this;
        }
        public Builder setTransferMode(int to) { mode = to; return this; }
        public AudioTrack build() {
            int smallest = getMinBufferSize(format);
            if (smallest < 0) throw new UnsupportedOperationException("DDB cannot play sound of this kind");
            return new AudioTrack(attributes, format, bufferSize == 0 ? smallest : bufferSize, mode, 0);
        }
    }
}
