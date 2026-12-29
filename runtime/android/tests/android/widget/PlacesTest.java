package android.widget;

import android.view.Gravity;
import android.view.Layouts;
import android.view.View;
import ddb.testing.Check;
import java.util.List;

import static android.view.Layouts.lay;
import static android.view.Layouts.place;
import static android.view.Layouts.sized;

/** Where the groups put their views. */
final class PlacesTest {
    private static final int WRAP = -2, FULL = -1;
    private static final Layouts APP = new Layouts();

    static void framesPutThemAtTheirSides() {
        FrameLayout group = new FrameLayout(APP);
        group.setPadding(1, 2, 3, 4);
        View corner = sized(APP, 10, 20), end = sized(APP, 10, 20), middle = sized(APP, 10, 20), full = new View(APP), gone = sized(APP, 1, 1);
        FrameLayout.LayoutParams wanted = new FrameLayout.LayoutParams(WRAP, WRAP, Gravity.RIGHT | Gravity.BOTTOM);
        wanted.setMargins(5, 6, 7, 8);
        group.addView(corner, new FrameLayout.LayoutParams(WRAP, WRAP));
        group.addView(end, wanted);
        group.addView(middle, new FrameLayout.LayoutParams(WRAP, WRAP, Gravity.CENTER));
        group.addView(full);
        group.addView(gone);
        gone.setVisibility(View.GONE);
        lay(group, 104, 106);
        Check.equal(List.of(1, 2, 11, 22), place(corner));
        Check.equal(List.of(84, 74, 94, 94), place(end));
        Check.equal(List.of(46, 42, 56, 62), place(middle));
        Check.equal(List.of(1, 2, 101, 102), place(full));
        Check.equal(List.of(0, 0, 0, 0), place(gone));
        group.removeView(full);
        group.measure(0, 0);
        Check.equal(List.of(26, 40), List.of(group.getMeasuredWidth(), group.getMeasuredHeight()));
    }

    static void rowsShareTheirRoom() {
        LinearLayout row = new LinearLayout(APP);
        View fixed = sized(APP, 20, 10), one = new View(APP), two = new View(APP), gone = sized(APP, 50, 50);
        row.addView(fixed);
        row.addView(one, new LinearLayout.LayoutParams(0, FULL, 1));
        row.addView(two, new LinearLayout.LayoutParams(0, 5, 3));
        row.addView(gone);
        gone.setVisibility(View.GONE);
        lay(row, 100, 30);
        Check.equal(List.of(0, 0, 20, 10), place(fixed));
        Check.equal(List.of(20, 0, 40, 30), place(one));
        Check.equal(List.of(40, 0, 100, 5), place(two));
    }

    static void columnsHaveSidesToo() {
        LinearLayout column = new LinearLayout(APP);
        column.setOrientation(LinearLayout.VERTICAL);
        column.setGravity(Gravity.CENTER);
        View one = sized(APP, 20, 10), two = sized(APP, 40, 10);
        LinearLayout.LayoutParams right = new LinearLayout.LayoutParams(WRAP, WRAP);
        right.gravity = Gravity.RIGHT;
        right.topMargin = 5;
        column.addView(one, new LinearLayout.LayoutParams(WRAP, WRAP));
        column.addView(two, right);
        lay(column, 100, 45);
        Check.equal(List.of(40, 10, 60, 20), place(one));
        Check.equal(List.of(60, 25, 100, 35), place(two));
        column.measure(0, 0);
        Check.equal(List.of(40, 25), List.of(column.getMeasuredWidth(), column.getMeasuredHeight()));
    }

    private static View add(RelativeLayout group, int id, int... rules) {
        View view = sized(APP, 10, 10);
        view.setId(id);
        RelativeLayout.LayoutParams params = new RelativeLayout.LayoutParams(WRAP, WRAP);
        for (int i = 0; i < rules.length; i += 2) params.addRule(rules[i], rules[i + 1]);
        group.addView(view, params);
        return view;
    }
    static void viewsArePlacedByOthers() {
        RelativeLayout group = new RelativeLayout(APP);
        // The first one is placed by one that comes later.
        View left = add(group, 1, RelativeLayout.LEFT_OF, 2, RelativeLayout.ALIGN_TOP, 2);
        View middle = add(group, 2, RelativeLayout.CENTER_IN_PARENT, RelativeLayout.TRUE);
        View below = add(group, 3, RelativeLayout.BELOW, 2, RelativeLayout.ALIGN_LEFT, 2);
        View corner = add(group, 4, RelativeLayout.ALIGN_PARENT_END, RelativeLayout.TRUE, RelativeLayout.ALIGN_PARENT_BOTTOM, RelativeLayout.TRUE);
        View wide = add(group, 5, RelativeLayout.END_OF, 2, RelativeLayout.ALIGN_PARENT_RIGHT, RelativeLayout.TRUE, RelativeLayout.ABOVE, 2);
        View lost = add(group, 6, RelativeLayout.BELOW, 99);
        lay(group, 110, 110);
        Check.equal(List.of(40, 50, 50, 60), place(left));
        Check.equal(List.of(50, 50, 60, 60), place(middle));
        Check.equal(List.of(50, 60, 60, 70), place(below));
        Check.equal(List.of(100, 100, 110, 110), place(corner));
        Check.equal(List.of(60, 40, 110, 50), place(wide));
        Check.equal(List.of(0, 0, 10, 10), place(lost));
    }
    static void circlesOfViewsEnd() {
        RelativeLayout group = new RelativeLayout(APP);
        add(group, 1, RelativeLayout.RIGHT_OF, 2);
        View other = add(group, 2, RelativeLayout.RIGHT_OF, 1);
        lay(group, 100, 100);
        Check.equal(10, other.getWidth());
    }
}
