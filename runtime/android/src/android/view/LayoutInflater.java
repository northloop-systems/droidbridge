package android.view;

import android.content.Context;
import android.content.res.TypedArray;
import android.content.res.XmlResourceParser;
import android.util.AttributeSet;
import android.util.Xml;
import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.util.Objects;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** Makes views as the XML of a layout describes them. */
public class LayoutInflater {
    public interface Factory { View onCreateView(String name, Context context, AttributeSet attributes); }
    public interface Factory2 extends Factory { View onCreateView(View parent, String name, Context context, AttributeSet attributes); }
    public interface Filter { boolean onLoadClass(Class<?> type); }

    /** Where views are that XML names without a package. */
    private static final String[] PACKAGES = {"android.widget.", "android.webkit.", "android.app.", "android.view."};

    private final Context context;
    private Factory factory;
    private Factory2 factory2;
    private Filter filter;

    protected LayoutInflater(Context context) { this.context = Objects.requireNonNull(context, "context"); }
    protected LayoutInflater(LayoutInflater like, Context context) {
        this(context);
        factory = like.factory;
        factory2 = like.factory2;
        filter = like.filter;
    }
    public static LayoutInflater from(Context context) { return new LayoutInflater(context); }
    public LayoutInflater cloneInContext(Context other) { return new LayoutInflater(this, other); }

    public void setFactory(Factory value) { factory = value; }
    public void setFactory2(Factory2 value) { factory = factory2 = value; }
    public final Factory getFactory() { return factory; }
    public final Factory2 getFactory2() { return factory2; }
    public Filter getFilter() { return filter; }
    public void setFilter(Filter value) { filter = value; }
    public Context getContext() { return context; }

    public View inflate(int resource, ViewGroup root) { return inflate(resource, root, root != null); }
    public View inflate(int resource, ViewGroup root, boolean attachToRoot) {
        try (XmlResourceParser parser = context.getResources().getLayout(resource)) {
            return inflate(parser, root, attachToRoot);
        }
    }
    public View inflate(XmlPullParser parser, ViewGroup root) { return inflate(parser, root, root != null); }
    /** The new view, or {@code root} when they went into that. */
    public View inflate(XmlPullParser parser, ViewGroup root, boolean attachToRoot) {
        try {
            start(parser);
            if (parser.getName().equals("merge")) {
                if (root == null || !attachToRoot) throw new InflateException("<merge /> can be used only with a valid ViewGroup root and attachToRoot=true");
                fill(parser, root);
                return root;
            }
            View view = make(root, parser, Xml.asAttributeSet(parser));
            ViewGroup.LayoutParams place = root == null ? null : root.generateLayoutParams(Xml.asAttributeSet(parser));
            fill(parser, view);
            if (attachToRoot && root != null) {
                root.addView(view, place);
                return root;
            }
            if (place != null) view.setLayoutParams(place);
            return view;
        } catch (XmlPullParserException | IOException wrong) {
            throw new InflateException(parser.getPositionDescription() + ": " + wrong.getMessage(), wrong);
        }
    }
    private static void start(XmlPullParser parser) throws XmlPullParserException, IOException {
        for (int type = parser.getEventType(); type != XmlPullParser.START_TAG; type = parser.next())
            if (type == XmlPullParser.END_DOCUMENT) throw new InflateException(parser.getPositionDescription() + ": No start tag found!");
    }

    /** Make everything inside the element that the parser is at, and leave it at the end of that. */
    private void fill(XmlPullParser parser, View parent) throws XmlPullParserException, IOException {
        int depth = parser.getDepth();
        for (int type = parser.next(); type != XmlPullParser.END_DOCUMENT && (type != XmlPullParser.END_TAG || parser.getDepth() > depth); type = parser.next()) {
            if (type != XmlPullParser.START_TAG) continue;
            switch (parser.getName()) {
                case "requestFocus":
                    parent.requestFocus();
                    skip(parser);
                    break;
                case "tag":
                    TypedArray tag = context.obtainStyledAttributes(Xml.asAttributeSet(parser), new int[] {android.R.attr.id, android.R.attr.value});
                    parent.setTag(tag.getResourceId(0, 0), tag.getText(1));
                    tag.recycle();
                    skip(parser);
                    break;
                case "include":
                    include(parser, group(parser, parent));
                    skip(parser);
                    break;
                case "merge": throw new InflateException(parser.getPositionDescription() + ": <merge /> must be the root element");
                default:
                    ViewGroup group = group(parser, parent);
                    AttributeSet attributes = Xml.asAttributeSet(parser);
                    View view = make(parent, parser, attributes);
                    ViewGroup.LayoutParams place = group.generateLayoutParams(attributes);
                    fill(parser, view);
                    group.addView(view, place);
            }
        }
        parent.onFinishInflate();
    }
    private static ViewGroup group(XmlPullParser parser, View parent) {
        if (parent instanceof ViewGroup) return (ViewGroup) parent;
        throw new InflateException(parser.getPositionDescription() + ": " + parent.getClass().getName() + " cannot have views inside");
    }
    private static void skip(XmlPullParser parser) throws XmlPullParserException, IOException {
        int depth = parser.getDepth();
        while (parser.next() != XmlPullParser.END_TAG || parser.getDepth() > depth) if (parser.getEventType() == XmlPullParser.END_DOCUMENT) return;
    }

    /** Another layout in the place of this element, which may say other things about its place, id and visibility. */
    private void include(XmlPullParser parser, ViewGroup parent) throws XmlPullParserException, IOException {
        AttributeSet attributes = Xml.asAttributeSet(parser);
        int layout = attributes.getAttributeResourceValue(null, "layout", 0);
        if (layout == 0) throw new InflateException(parser.getPositionDescription() + ": You must specify a valid layout reference.");
        try (XmlResourceParser other = context.getResources().getLayout(layout)) {
            start(other);
            if (other.getName().equals("merge")) {
                fill(other, parent);
                return;
            }
            View view = make(parent, other, other);
            ViewGroup.LayoutParams place = parent.generateLayoutParams(other);
            fill(other, view);
            TypedArray own = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.layout_width, android.R.attr.layout_height, android.R.attr.id, android.R.attr.visibility});
            if (own.hasValue(0) && own.hasValue(1)) place = parent.generateLayoutParams(attributes);
            if (own.hasValue(2)) view.setId(own.getResourceId(2, View.NO_ID));
            if (own.hasValue(3)) view.setVisibility(ViewXml.VISIBILITIES[own.getInt(3, 0)]);
            own.recycle();
            parent.addView(view, place);
        }
    }

    private View make(View parent, XmlPullParser parser, AttributeSet attributes) {
        String name = parser.getName().equals("view") ? attributes.getClassAttribute() : parser.getName();
        if (name == null) throw new InflateException(parser.getPositionDescription() + ": a view without a class");
        try {
            View view = factory2 != null ? factory2.onCreateView(parent, name, context, attributes) : factory != null ? factory.onCreateView(name, context, attributes) : null;
            if (view != null) return view;
            return name.indexOf('.') < 0 ? onCreateView(parent, name, attributes) : createView(name, null, attributes);
        } catch (ClassNotFoundException missing) {
            throw new InflateException(parser.getPositionDescription() + ": Error inflating class " + name, missing);
        }
    }
    protected View onCreateView(View parent, String name, AttributeSet attributes) throws ClassNotFoundException { return onCreateView(name, attributes); }
    protected View onCreateView(String name, AttributeSet attributes) throws ClassNotFoundException {
        for (String each : PACKAGES) {
            try {
                return createView(name, each, attributes);
            } catch (ClassNotFoundException further) {
                // It is in another one.
            }
        }
        throw new ClassNotFoundException(name);
    }
    public final View createView(String name, String prefix, AttributeSet attributes) throws ClassNotFoundException {
        String full = prefix == null ? name : prefix + name;
        Class<? extends View> type;
        try {
            type = context.getClassLoader().loadClass(full).asSubclass(View.class);
        } catch (ClassCastException other) {
            throw new InflateException("Class is not a View " + full, other);
        }
        if (filter != null && !filter.onLoadClass(type)) throw new InflateException("Class not allowed to be inflated " + full);
        try {
            return type.getConstructor(Context.class, AttributeSet.class).newInstance(context, attributes);
        } catch (InvocationTargetException failure) {
            throw new InflateException("Error inflating class " + full, failure.getCause());
        } catch (ReflectiveOperationException wrong) {
            throw new InflateException("Error inflating class " + full, wrong);
        }
    }
}
