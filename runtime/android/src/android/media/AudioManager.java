package android.media;

/** The volume that an app sees never changes. The window's own keys do that. */
public class AudioManager {
    private static final int VOLUME = 8;
    private static final int MAX_VOLUME = 15;

    public int getStreamVolume(int stream) { return VOLUME; }
    public int getStreamMaxVolume(int stream) { return MAX_VOLUME; }
}
