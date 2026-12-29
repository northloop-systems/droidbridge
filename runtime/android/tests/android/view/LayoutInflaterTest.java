package android.view;

import android.R;
import android.content.Context;
import android.content.res.Resources;
import android.util.AttributeSet;
import android.util.TypedValue;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import ddb.runtime.XmlFile;
import ddb.testing.Check;
import java.util.List;

import static ddb.runtime.XmlFile.element;

final class LayoutInflaterTest {
    private static final int DEC = TypedValue.TYPE_INT_DEC, SIZE = TypedValue.TYPE_DIMENSION, BOOL = TypedValue.TYPE_INT_BOOLEAN, REFERENCE = TypedValue.TYPE_REFERENCE;
    private static final int ID = 0x7f050001, OTHER = 0x7f050002;

    public static final class Own extends FrameLayout {
        int finished;
        public Own(Context context, AttributeSet attributes) { super(context, attributes); }
        @Override protected void onFinishInflate() { finished = getChildCount(); }
    }
    public static final class Broken extends View {
        public Broken(Context context, AttributeSet attributes) {
            super(context, attributes);
            throw new ArithmeticException("in the view");
        }
    }
    public static final class NoXml extends View { public NoXml(Context context) { super(context); } }

    private static XmlFile sized(XmlFile file) { return file.with(R.attr.layout_width, DEC, -1).with(R.attr.layout_height, SIZE, XmlFile.pixels(40)); }

    static void makesViewsAsTheyAreDescribed() {
        XmlFile button = sized(element("Button")).with(R.attr.id, REFERENCE, ID).with(R.attr.text, REFERENCE, Layouts.TEXT).with(R.attr.onClick, "pressed")
                .with(R.attr.enabled, REFERENCE, Layouts.SWITCH).with(R.attr.layout_weight, TypedValue.TYPE_FLOAT, Float.floatToIntBits(1.5f)).with(R.attr.layout_margin, SIZE, XmlFile.pixels(3))
                .with(R.attr.layout_marginLeft, SIZE, XmlFile.pixels(9));
        XmlFile text = sized(element("TextView")).with(R.attr.text, "plain").with(R.attr.visibility, DEC, 2).with(R.attr.tag, "mark").with(R.attr.paddingHorizontal, SIZE, XmlFile.pixels(5))
                .with(R.attr.paddingTop, SIZE, XmlFile.pixels(6));
        Layouts app = new Layouts(element("LinearLayout", button, text, element("requestFocus"), element("tag").with(R.attr.id, REFERENCE, OTHER).with(R.attr.value, "kept"))
                .with(R.attr.orientation, DEC, LinearLayout.VERTICAL));
        LinearLayout root = (LinearLayout) app.inflate(null);
        Check.equal(List.of(LinearLayout.VERTICAL, 2, "kept"), List.of(root.getOrientation(), root.getChildCount(), root.getTag(OTHER)));
        Button first = root.findViewById(ID);
        LinearLayout.LayoutParams place = (LinearLayout.LayoutParams) first.getLayoutParams();
        Check.equal(List.of("words", false, 1.5f, -1, 40, 3, 3), List.of(first.getText().toString(), first.isEnabled(), place.weight, place.width, place.height, place.leftMargin, place.bottomMargin));
        first.performClick();
        Check.equal(first, app.clicked);
        TextView second = root.findViewWithTag("mark");
        Check.equal(List.of("plain", View.GONE, 5, 6, 5, 0), List.of(second.getText().toString(), second.getVisibility(), second.getPaddingLeft(), second.getPaddingTop(), second.getPaddingRight(), second.getPaddingBottom()));
    }

    static void theAppHasItsOwnViews() {
        String name = Own.class.getName();
        Own own = (Own) new Layouts(element(name, element("View"), element("view").plain("class", name))).inflate(null);
        Check.equal(2, own.finished);
        Check.that(own.getChildAt(1) instanceof Own, "named by its class");
    }

    static void layoutsAreInsideOfOthers() {
        XmlFile part = sized(element("TextView")).with(R.attr.id, REFERENCE, ID);
        Layouts app = new Layouts(element("FrameLayout", element("include").plain("layout", REFERENCE, Layouts.FIRST + 1),
                element("include").plain("layout", REFERENCE, Layouts.FIRST + 1).with(R.attr.id, REFERENCE, OTHER).with(R.attr.visibility, DEC, 1)
                        .with(R.attr.layout_width, SIZE, XmlFile.pixels(7)).with(R.attr.layout_height, SIZE, XmlFile.pixels(8)),
                element("include").plain("layout", REFERENCE, Layouts.FIRST + 2)), part, element("merge", element("View"), element("View")));
        ViewGroup root = (ViewGroup) app.inflate(null);
        Check.equal(4, root.getChildCount());
        Check.equal(List.of(ID, -1, 40), List.of(root.getChildAt(0).getId(), root.getChildAt(0).getLayoutParams().width, root.getChildAt(0).getLayoutParams().height));
        View changed = root.findViewById(OTHER);
        Check.equal(List.of(View.INVISIBLE, 7, 8), List.of(changed.getVisibility(), changed.getLayoutParams().width, changed.getLayoutParams().height));
    }

    static void goesIntoItsParent() {
        Layouts app = new Layouts(sized(element("View")), element("merge", element("View"), element("View")));
        LayoutInflater inflater = LayoutInflater.from(app);
        FrameLayout root = new FrameLayout(app);
        Check.equal(root, inflater.inflate(Layouts.FIRST, root));
        View apart = inflater.inflate(Layouts.FIRST, root, false);
        Check.that(apart.getParent() == null && apart.getLayoutParams() instanceof FrameLayout.LayoutParams && apart.getLayoutParams().height == 40, "only its place is known");
        Check.equal(null, inflater.inflate(Layouts.FIRST, null).getLayoutParams());
        Check.equal(root, inflater.inflate(Layouts.FIRST + 1, root));
        Check.equal(3, root.getChildCount());
        Check.fails(InflateException.class, "merge", () -> inflater.inflate(Layouts.FIRST + 1, null));
        Check.fails(InflateException.class, "merge", () -> inflater.inflate(Layouts.FIRST + 1, root, false));
        Check.fails(Resources.NotFoundException.class, "no resource", () -> inflater.inflate(Layouts.FIRST + 2, null));
    }

    static void factoriesComeFirst() {
        Layouts app = new Layouts(element("Mine", element("Other")));
        LayoutInflater inflater = LayoutInflater.from(app);
        inflater.setFactory((name, context, attributes) -> name.equals("Mine") ? new FrameLayout(context) : new TextView(context));
        Check.that(((ViewGroup) inflater.cloneInContext(app).inflate(Layouts.FIRST, null)).getChildAt(0) instanceof TextView, "both are the app's");
        LayoutInflater strict = LayoutInflater.from(new Layouts(element("View")));
        strict.setFilter(type -> false);
        Check.fails(InflateException.class, "not allowed", () -> strict.inflate(Layouts.FIRST, null));
    }

    private static InflateException fails(String why, XmlFile layout) { return Check.fails(InflateException.class, why, () -> new Layouts(layout).inflate(null)); }
    static void saysWhatIsWrong() {
        fails("Error inflating class None", element("None"));
        fails("Error inflating class a.None", element("a.None"));
        fails("not a View", element("java.lang.String"));
        fails("Error inflating", element(NoXml.class.getName()));
        fails("without a class", element("view"));
        fails("must be the root", element("FrameLayout", element("merge")));
        fails("cannot have views inside", element("TextView", element("View")));
        fails("valid layout reference", element("FrameLayout", element("include")));
        Check.equal("in the view", fails("Error inflating", element(Broken.class.getName())).getCause().getMessage());
        Layouts none = new Layouts(element("Button").with(R.attr.onClick, "nothing"), element("Button").with(R.attr.onClick, "broken"));
        Check.fails(IllegalStateException.class, "Could not find method nothing", () -> none.inflate(null).performClick());
        Check.fails(IllegalStateException.class, "Could not execute", () -> LayoutInflater.from(none).inflate(Layouts.FIRST + 1, null).performClick());
    }
}
