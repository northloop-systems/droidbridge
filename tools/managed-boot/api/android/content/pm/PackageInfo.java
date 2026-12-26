package android.content.pm;

/** Local package metadata snapshot. No installation database or permission grants implied. */
public class PackageInfo {
    public String packageName;
    public String versionName;
    @Deprecated public int versionCode;
    private int versionCodeMajor;
    public ApplicationInfo applicationInfo;

    public long getLongVersionCode() { return (long) versionCodeMajor << 32 | Integer.toUnsignedLong(versionCode); }
    public void setLongVersionCode(long value) { versionCode = (int) value; versionCodeMajor = (int) (value >>> 32); }
}
