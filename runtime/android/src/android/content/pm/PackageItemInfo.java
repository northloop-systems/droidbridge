package android.content.pm;

import android.content.res.XmlResourceParser;
import android.os.Bundle;

public class PackageItemInfo {
    public String name;
    public String packageName;
    public int labelRes;
    public CharSequence nonLocalizedLabel;
    public Bundle metaData;

    /** The file that the metadata refers to, or null. */
    public XmlResourceParser loadXmlMetaData(PackageManager packages, String key) {
        int id = metaData == null ? 0 : metaData.getInt(key);
        return id == 0 ? null : packages.getXml(packageName, id, null);
    }
}
