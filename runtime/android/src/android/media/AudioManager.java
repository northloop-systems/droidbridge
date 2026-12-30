package android.media;

/** The volume that an app sees never changes. The window's own keys do that. */
public class AudioManager {
    public static final String PROPERTY_OUTPUT_SAMPLE_RATE = "android.media.property.OUTPUT_SAMPLE_RATE";
    public static final String PROPERTY_OUTPUT_FRAMES_PER_BUFFER = "android.media.property.OUTPUT_FRAMES_PER_BUFFER";
    private static final int VOLUME = 8;
    private static final int MAX_VOLUME = 15;

    public int getStreamVolume(int stream) { return VOLUME; }
    public int getStreamMaxVolume(int stream) { return MAX_VOLUME; }

    /** What suits the sound of a desktop best. An app may still use something else. */
    public String getProperty(String key) {
        switch (key) {
            case PROPERTY_OUTPUT_SAMPLE_RATE: return "48000";
            case PROPERTY_OUTPUT_FRAMES_PER_BUFFER: return "480";
            default: return null;
        }
    }
}
