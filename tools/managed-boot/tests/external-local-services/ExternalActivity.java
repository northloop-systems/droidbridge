package org.northloop.external;

import android.app.Activity;
import android.graphics.Canvas;
import android.os.Bundle;
import android.view.View;

public final class ExternalActivity extends Activity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        ServiceApplication app=(ServiceApplication)getApplication();
        ServiceApplication.require(app.creates==1 && app.binds==1 && app.connected==2 && app.nulls==1,"startup connection order");
        try { unbindService(app.first); throw new AssertionError("foreign owner unbind accepted"); } catch (IllegalArgumentException expected) { }
        ServiceApplication.Listener activityClient=app.new Listener();
        ServiceApplication.require(bindService(app.request(),activityClient,BIND_AUTO_CREATE),"Activity bind refused");
        ServiceApplication.require(app.connected==2,"inline Activity connection");
        setContentView(new View(this) { @Override protected void onDraw(Canvas canvas) {
            ServiceApplication.require(app.connected==3 && app.destroys==0,"not connected by render boundary");
            app.unbindService(app.first);
            // The Activity-owned client is auto-retired; the second Application-owned
            // client remains until process retirement and drives final onUnbind/onDestroy.
            canvas.drawColor(0xff112233);
            System.err.println("DDB authored local service real binder and owner isolation verified");
        } });
    }
}
