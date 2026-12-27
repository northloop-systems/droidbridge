package android.content.pm;

public class ApplicationInfo extends PackageItemInfo {
    public String className;
    public String nativeLibraryDir;
    public String processName;
    public String appComponentFactory;
    public int minSdkVersion;
    public int targetSdkVersion;
    public boolean enabled = true;
}
