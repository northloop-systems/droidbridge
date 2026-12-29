package android.view;

import android.os.Binder;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import ddb.runtime.MainThread;

/** What all views of a shown window share. It puts them where they belong when one of them wants that. */
final class Root {
    private static final int MOST_ROUNDS = 5;

    final IBinder token = new Binder();
    final ViewTreeObserver observer = new ViewTreeObserver();
    final Display display;
    private final View top;
    boolean focused;
    boolean waiting;
    boolean busy;
    private boolean again;

    Root(View top, Display display) {
        this.top = top;
        this.display = display;
    }

    void layOut() {
        // What changes meanwhile is looked at right afterwards.
        if (busy) again = true;
        // The other bridge has no loop that could do it later.
        else if (!MainThread.hasLoop()) now();
        else if (!waiting) {
            waiting = true;
            new Handler(Looper.getMainLooper()).post(this::now);
        }
    }

    void now() {
        waiting = false;
        if (top.root() != this) return;
        busy = true;
        try {
            for (int round = 0; round < MOST_ROUNDS; round++) {
                again = false;
                int width = display.getWidth(), height = display.getHeight();
                top.measure(View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(height, View.MeasureSpec.EXACTLY));
                top.layout(0, 0, width, height);
                if (!again) break;
            }
        } finally {
            busy = false;
        }
        top.placed();
        observer.dispatchOnGlobalLayout();
        observer.dispatchOnPreDraw();
    }
}
