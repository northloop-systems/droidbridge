package android.view;

import android.content.Context;
import android.content.ContextWrapper;
import android.content.res.Resources;
import ddb.runtime.TestApp;
import ddb.runtime.XmlFile;
import java.util.HashMap;
import java.util.Map;

/** An app with these layouts, called 0x7f000000 and so on, and one string and one switch. */
public final class Layouts extends ContextWrapper {
    public static final int FIRST = 0x7f000000, TEXT = 0x7f010000, SWITCH = 0x7f020000;
    private final Resources resources;
    public View clicked;

    public Layouts(XmlFile... layouts) {
        super(TestApp.context());
        Map<Integer, Resources.Entry> all = new HashMap<>();
        for (int i = 0; i < layouts.length; i++) all.put(FIRST + i, new Resources.Entry("layout", "l" + i, new Resources.PackedFile(String.valueOf(i))));
        all.put(TEXT, new Resources.Entry("string", "text", "words"));
        all.put(SWITCH, new Resources.Entry("bool", "switch", false));
        resources = new Resources("test.app", all);
        resources.ddbFiles(path -> layouts[Integer.parseInt(path)].bytes());
    }
    @Override public Resources getResources() { return resources; }
    @Override public Resources.Theme getTheme() { return resources.newTheme(); }

    public View inflate(ViewGroup root) { return LayoutInflater.from(this).inflate(FIRST, root); }
    /** What a button's XML may name. */
    public void pressed(View view) { clicked = view; }
    public void broken(View view) { throw new ArithmeticException("in the app"); }

    /** Its size and place as in a window of this size. */
    public static void lay(View view, int width, int height) {
        view.measure(View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(height, View.MeasureSpec.EXACTLY));
        view.layout(0, 0, width, height);
    }
    public static java.util.List<Integer> place(View view) { return java.util.List.of(view.getLeft(), view.getTop(), view.getRight(), view.getBottom()); }
    /** One that wants to be this large. */
    public static View sized(Context context, int width, int height) {
        return new View(context) {
            @Override protected void onMeasure(int widthSpec, int heightSpec) { setMeasuredDimension(resolveSize(width, widthSpec), resolveSize(height, heightSpec)); }
        };
    }
}
