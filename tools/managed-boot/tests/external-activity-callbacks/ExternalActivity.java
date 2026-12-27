package org.northloop.external;

import android.app.Activity;
import android.graphics.Canvas;
import android.os.Bundle;
import android.view.View;

public final class ExternalActivity extends Activity {
    final CallbackApplication.Listener duplicate = new CallbackApplication.Listener("B",null);
    private final Activity other = new Activity();
    public ExternalActivity() {
        registerActivityLifecycleCallbacks(new CallbackApplication.Listener("A",null));
        registerActivityLifecycleCallbacks(duplicate);
        registerActivityLifecycleCallbacks(duplicate);
        // An unattached other instance must not capture this instance's dispatch.
        other.registerActivityLifecycleCallbacks(new CallbackApplication.Listener("WRONG",null));
        other.unregisterActivityLifecycleCallbacks(duplicate);
    }
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        try { registerActivityLifecycleCallbacks(null); throw new AssertionError("null accepted"); }
        catch (NullPointerException expected) { }
        setContentView(new View(this) { @Override protected void onDraw(Canvas c) { c.drawColor(0xff112233); } });
    }
}
