package org.northloop.external;

import android.app.Activity;
import android.os.Bundle;
import android.view.View;
import android.graphics.Canvas;
import android.support.ddbfixture.SupportColor;

public final class ExternalActivity extends Activity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (SupportColor.Value.class.getClassLoader() != getClass().getClassLoader())
            throw new AssertionError("support class escaped application loader");
        setContentView(new View(this) {
            @Override protected void onDraw(Canvas canvas) {
                canvas.drawColor(SupportColor.Value.rgb());
            }
        });
    }
}
