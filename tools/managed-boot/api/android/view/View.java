package android.view;

import android.content.Context;
import android.graphics.Canvas;

public class View {
    private final Context context;

    public View(Context owner) {
        if (owner == null) throw new IllegalArgumentException("fixture view requires its context");
        context = owner;
    }

    public Context getContext() { return context; }

    protected void onDraw(Canvas target) { }

    public final void draw(Canvas target) { onDraw(target); }
}
