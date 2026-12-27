package org.northloop.external;

import android.app.Activity;
import android.os.Bundle;
import android.graphics.Canvas;
import android.view.View;

public final class ExternalActivity extends Activity {
    private LifecycleApplication owner() { return (LifecycleApplication)getApplication(); }
    @Override protected void onCreate(Bundle state) {
        owner().body("beforeC");
        super.onCreate(state);
        owner().body("afterC");
        Bundle b=new Bundle();
        b.putString("text","value");
        b.putString("null",null);
        b.putInt("int",7);
        b.putString("empty","");
        b.putString(null,"null-key");
        if (!"value".equals(b.getString("text","fallback")) || !b.getString("empty","fallback").isEmpty()
                || !"fallback".equals(b.getString("absent","fallback")) || !"fallback".equals(b.getString("null","fallback"))
                || !"fallback".equals(b.getString("int","fallback")) || b.getString("int") != null
                || !"null-key".equals(b.getString(null,"fallback")) || b.getString("absent",null)!=null)
            throw new AssertionError("Bundle string fallback semantics");
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas c) { c.drawColor(0xff112233); }
        });
    }
    @Override protected void onStart() { owner().body("beforeS"); super.onStart(); owner().body("afterS"); }
    @Override protected void onPostResume() { super.onPostResume(); owner().body("postResumeBody"); }
    @Override protected void onDestroy() { owner().body("beforeX"); super.onDestroy(); owner().body("afterX"); }
}
