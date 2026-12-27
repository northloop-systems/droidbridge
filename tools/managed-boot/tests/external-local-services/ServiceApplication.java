package org.northloop.external;

import android.app.Application;
import android.app.Service;
import android.content.ComponentName;
import android.content.Intent;
import android.content.ServiceConnection;
import android.os.Binder;
import android.os.IBinder;
import android.os.Looper;

public final class ServiceApplication extends Application {
    String mode;
    int creates, binds, unbinds, destroys, connected, nulls;
    ValueBinder real;
    Listener first = new Listener(), second = new Listener();
    static void require(boolean ok, String msg) { if (!ok) throw new AssertionError(msg); }
    static void mainThread() { require(Looper.myLooper()==Looper.getMainLooper(),"not main Looper"); }
    Intent request() { return new Intent(this, Local.class).setAction("fixture.local").putExtra("value",17); }
    final class Listener implements ServiceConnection {
        @Override public void onServiceConnected(ComponentName name, IBinder binder) {
            mainThread(); require(name.equals(new ComponentName(ServiceApplication.this,Local.class)),"wrong component");
            require(binder instanceof ValueBinder,"fabricated binder");
            ValueBinder value=(ValueBinder)binder;
            require(value.read()==17,"wrong service result");
            if (real == null) real=value; else require(real==value,"not cached binder");
            connected++;
            if ("connection-error".equals(mode)) throw new IllegalStateException("authored connection failure");
        }
        @Override public void onServiceDisconnected(ComponentName name) { throw new AssertionError("fabricated disconnection"); }
    }
    static final class ValueBinder extends Binder {
        final int value;
        ValueBinder(int value) { this.value=value; }
        int read() { return value; }
    }
    public static final class Local extends Service {
        private ServiceApplication app() { return (ServiceApplication)getApplication(); }
        @Override public void onCreate() { mainThread(); require(getApplicationContext()==app(),"wrong attached service context"); app().creates++; }
        @Override public IBinder onBind(Intent intent) {
            mainThread(); app().binds++; require(intent.getIntExtra("value",0)==17,"bind request copy");
            if ("bind-error".equals(app().mode)) throw new IllegalStateException("authored service bind failure");
            return new ValueBinder(intent.getIntExtra("value",0));
        }
        @Override public boolean onUnbind(Intent intent) { mainThread(); require(intent.getIntExtra("value",0)==17,"unbind intent copy"); app().unbinds++; return false; }
        @Override public void onDestroy() {
            mainThread(); app().destroys++;
            if ("destroy-error".equals(app().mode)) throw new IllegalStateException("authored late service destroy failure");
            if ("normal".equals(app().mode)) {
                require(app().creates==1 && app().binds==1 && app().unbinds==1 && app().destroys==1 && app().connected==3 && app().nulls==1,"service lifecycle counts");
                System.err.println("DDB authored final sole local service destruction verified");
            }
        }
    }
    public static final class NullService extends Service {
        @Override public IBinder onBind(Intent intent) { mainThread(); return null; }
        @Override public boolean onUnbind(Intent intent) { mainThread(); return false; }
    }
    public static class Forbidden extends Service { @Override public IBinder onBind(Intent i) { throw new AssertionError("forbidden service launched"); } }
    public static final class Remote extends Forbidden { }
    public static final class Permissioned extends Forbidden { }
    static ServiceConnection unexpected() { return new ServiceConnection() {
        @Override public void onServiceConnected(ComponentName name, IBinder b) { throw new AssertionError("unexpected service connected"); }
        @Override public void onServiceDisconnected(ComponentName name) { throw new AssertionError("unexpected disconnection"); }
        @Override public void onNullBinding(ComponentName name) { throw new AssertionError("unexpected null binding"); }
    }; }
    @Override public void onCreate() {
        mode=getApplicationInfo().metaData.getString("service-mode","normal");
        Intent initial=request(); require(bindService(initial,first,BIND_AUTO_CREATE),"first bind refused");
        initial.putExtra("value",1234);
        require(bindService(request(),second,BIND_AUTO_CREATE),"second bind refused");
        require(creates==0 && connected==0,"synchronous bind callback");
        ServiceConnection canceled=unexpected(); require(bindService(request(),canceled,BIND_AUTO_CREATE),"cancel bind"); unbindService(canceled);
        ServiceConnection nullConnection=new ServiceConnection() {
            @Override public void onServiceConnected(ComponentName n, IBinder b) { throw new AssertionError("fabricated null binder"); }
            @Override public void onServiceDisconnected(ComponentName n) { throw new AssertionError("unexpected disconnect"); }
            @Override public void onNullBinding(ComponentName n) { mainThread(); require(n.equals(new ComponentName(ServiceApplication.this,NullService.class)),"null component"); nulls++; unbindService(this); }
        };
        require(bindService(new Intent(this,NullService.class),nullConnection,BIND_AUTO_CREATE),"null bind refused");
        require(!bindService(new Intent(this,Forbidden.class),unexpected(),BIND_AUTO_CREATE),"exported bind accepted");
        require(!bindService(request().setPackage("other.application"),unexpected(),BIND_AUTO_CREATE),"foreign requested package accepted");
        Intent contradictory = new Intent(this,Forbidden.class) {
            @Override public ComponentName getComponent() { return new ComponentName(ServiceApplication.this,Local.class); }
        };
        require(!bindService(contradictory,unexpected(),BIND_AUTO_CREATE),"contradictory accessor escaped manifest snapshot");
        Intent contradictoryFlags = new Intent(this,Local.class) {
            @Override public int getFlags() { return 0; }
        }.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        try { bindService(contradictoryFlags,unexpected(),BIND_AUTO_CREATE); throw new AssertionError("contradictory flags accepted"); }
        catch (UnsupportedOperationException expected) { }
        require(!bindService(new Intent(this,Remote.class),unexpected(),BIND_AUTO_CREATE),"remote bind accepted");
        require(!bindService(new Intent(this,Permissioned.class),unexpected(),BIND_AUTO_CREATE),"permissioned bind accepted");
        require(!bindService(new Intent().setComponent(new ComponentName("other.application","other.Service")),unexpected(),BIND_AUTO_CREATE),"external bind accepted");
        require(!bindService(new Intent().setComponent(new ComponentName(getPackageName(),"org.northloop.external.Missing")),unexpected(),BIND_AUTO_CREATE),"undeclared bind accepted");
        try { bindService(new Intent("fixture.local"),unexpected(),BIND_AUTO_CREATE); throw new AssertionError("implicit bind accepted"); } catch (IllegalArgumentException expected) { }
        try { bindService(request(),first,BIND_AUTO_CREATE); throw new AssertionError("duplicate bind accepted"); } catch (IllegalArgumentException expected) { }
        try { bindService(request().setAction("different"),unexpected(),BIND_AUTO_CREATE); throw new AssertionError("different filter accepted"); } catch (UnsupportedOperationException expected) { }
        try { bindService(request(),unexpected(),0); throw new AssertionError("unsupported flags accepted"); } catch (UnsupportedOperationException expected) { }
        Throwable[] workerFailure={null}; Thread worker=new Thread(() -> { try { bindService(request(),unexpected(),BIND_AUTO_CREATE); } catch (Throwable t) { workerFailure[0]=t; } });
        worker.start(); try { worker.join(); } catch (InterruptedException e) { throw new AssertionError(e); }
        require(workerFailure[0] instanceof IllegalStateException,"worker bind accepted");
    }
}
