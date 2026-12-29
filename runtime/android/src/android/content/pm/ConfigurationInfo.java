package android.content.pm;

/** What the device can do. */
public class ConfigurationInfo {
    public static final int GL_ES_VERSION_UNDEFINED = 0;

    public int reqGlEsVersion;
    public int reqKeyboardType;
    public int reqNavigation;
    public int reqTouchScreen;
    public int reqInputFeatures;

    public String getGlEsVersion() { return (reqGlEsVersion >>> 16) + "." + (reqGlEsVersion & 0xffff); }
}
