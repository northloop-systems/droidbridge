package android.content.res;

import android.util.AttributeSet;
import org.xmlpull.v1.XmlPullParser;

/** Reads one of the app's XML files. */
public interface XmlResourceParser extends XmlPullParser, AttributeSet, AutoCloseable {
    @Override String getAttributeNamespace(int index);
    @Override void close();
}
