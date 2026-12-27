package ddb.runtime;

import android.app.AppComponentFactory;
import android.app.Application;
import android.app.Service;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.ServiceConnection;
import android.os.Binder;
import android.os.IBinder;
import android.os.Handler;
import android.os.Looper;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;

/** One main-Looper bound-service registry, with explicit local manifest admission only. */
final class LocalServices {
    private static final int LIMIT = 32;
    private final StartupProfile profile;
    private final Context context;
    private final ClassLoader loader;
    private final AppComponentFactory factory;
    private final Handler queue = new Handler(Looper.getMainLooper());
    private final List<Binding> bindings = new ArrayList<>();
    private final Map<String, Live> live = new LinkedHashMap<>();
    private final ArrayDeque<Runnable> pending = new ArrayDeque<>();
    private boolean scheduled, dispatching, closed, failed;

    LocalServices(StartupProfile profile, Context context, ClassLoader loader, AppComponentFactory factory) {
        this.profile = profile; this.context = context; this.loader = loader; this.factory = factory;
    }
    private static void requireMain() {
        if (Looper.myLooper() == null || Looper.myLooper() != Looper.getMainLooper())
            throw new IllegalStateException("local service binding requires main Looper");
    }
    private void check() { requireMain(); if (closed || failed) throw new IllegalStateException("local services unavailable"); }
    private static boolean sameFilter(Intent a, Intent b) {
        return Objects.equals(a.getComponent(), b.getComponent()) && Objects.equals(a.getAction(), b.getAction())
                && Objects.equals(a.getData(), b.getData()) && Objects.equals(a.getType(), b.getType())
                && Objects.equals(a.getCategories(), b.getCategories()) && Objects.equals(a.getPackage(), b.getPackage());
    }
    boolean bind(Context owner, Intent input, ServiceConnection connection, int flags) {
        check(); Objects.requireNonNull(input); Objects.requireNonNull(connection);
        // Validate the owned concrete snapshot, not potentially overridden caller accessors.
        Intent snapshot = new Intent(input);
        if (flags != Context.BIND_AUTO_CREATE || snapshot.getFlags() != 0)
            throw new UnsupportedOperationException("only local BIND_AUTO_CREATE and flag-free intents supported");
        ComponentName name = snapshot.getComponent();
        if (name == null) throw new IllegalArgumentException("explicit local service required");
        if (!profile.packageName.equals(name.getPackageName()) || !profile.localBoundServices.contains(name.getClassName())
                || (snapshot.getPackage() != null && !profile.packageName.equals(snapshot.getPackage()))) return false;
        if (bindings.size() >= LIMIT) throw new IllegalStateException("local service binding limit");
        for (Binding b : bindings) {
            if (b.owner == owner && b.connection == connection) throw new IllegalArgumentException("duplicate service connection");
            if (b.intent.getComponent().equals(name) && !sameFilter(b.intent, snapshot))
                throw new UnsupportedOperationException("multiple service intent filters unsupported");
        }
        Binding binding = new Binding(owner, connection, snapshot);
        bindings.add(binding);
        try { enqueue(() -> connect(binding)); }
        catch (RuntimeException | Error e) { bindings.remove(binding); throw e; }
        return true;
    }
    void unbind(Context owner, ServiceConnection connection) {
        check(); Objects.requireNonNull(connection);
        for (Binding b : new ArrayList<>(bindings)) if (b.owner == owner && b.connection == connection) {
            enqueue(() -> disconnect(b));
            bindings.remove(b);
            return;
        }
        throw new IllegalArgumentException("service connection not registered for this owner");
    }
    private void enqueue(Runnable work) {
        if (pending.size() >= LIMIT * 2) throw new IllegalStateException("local service queue limit");
        pending.addLast(work);
        if (!scheduled) {
            scheduled = true;
            if (!queue.post(() -> { scheduled = false; if (!closed) drain(); })) {
                pending.removeLast(); scheduled = false;
                throw new IllegalStateException("local service queue closed");
            }
        }
    }
    void drain() {
        check();
        if (dispatching) throw new IllegalStateException("recursive local service dispatch");
        dispatching = true;
        try {
            for (int i = 0; !pending.isEmpty(); i++) {
                if (i == LIMIT * 4) throw new IllegalStateException("local service dispatch limit");
                pending.removeFirst().run();
            }
        } catch (RuntimeException | Error e) { failed = true; throw e; }
        finally { dispatching = false; }
    }
    private void connect(Binding b) {
        if (!bindings.contains(b)) return; // unbound before the queued callback
        ComponentName component = b.intent.getComponent();
        if (component == null || !profile.packageName.equals(component.getPackageName())
                || !profile.localBoundServices.contains(component.getClassName()) || b.intent.getFlags() != 0
                || (b.intent.getPackage() != null && !profile.packageName.equals(b.intent.getPackage())))
            throw new IllegalStateException("local service snapshot outside manifest admission");
        String name = component.getClassName();
        Live instance = live.get(name);
        if (instance == null) {
            Service service;
            try { service = factory.instantiateService(loader, name, new Intent(b.intent)); }
            catch (ReflectiveOperationException e) { throw new IllegalStateException("local service construction failed", e); }
            if (service == null || service.getClass().getClassLoader() != loader || !service.getClass().getName().equals(name))
                throw new IllegalStateException("local service factory returned wrong component");
            service.ddbAttach(context, (Application)context.getApplicationContext());
            instance = new Live(service, new Intent(b.intent));
            live.put(name, instance);
            service.onCreate();
            instance.created = true;
            instance.binder = service.onBind(new Intent(instance.intent));
            if (instance.binder != null && (!(instance.binder instanceof Binder) || instance.binder.getClass().getClassLoader() != loader))
                throw new UnsupportedOperationException("only app-owned local Binder objects supported");
            instance.bound = true;
        }
        if (!sameFilter(instance.intent, b.intent)) throw new IllegalStateException("service binding filter changed");
        if (!bindings.contains(b)) { if (instance.clients == 0) destroy(name,instance); return; }
        b.instance = instance;
        instance.clients++;
        if (instance.binder == null) b.connection.onNullBinding(b.intent.getComponent());
        else b.connection.onServiceConnected(b.intent.getComponent(), instance.binder);
    }
    private void disconnect(Binding b) {
        if (b.instance == null) return;
        Live instance = b.instance; b.instance = null;
        if (--instance.clients == 0) destroy(b.intent.getComponent().getClassName(), instance);
    }
    private void destroy(String name, Live instance) {
        if (live.remove(name) != instance) throw new IllegalStateException("invalid service retirement");
        try { if (instance.bound) instance.service.onUnbind(new Intent(instance.intent)); }
        finally { if (instance.created) instance.service.onDestroy(); }
    }
    void retire(Context owner) {
        requireMain();
        if (closed) return;
        for (Binding b : new ArrayList<>(bindings)) if (b.owner == owner) {
            bindings.remove(b); disconnect(b);
        }
    }
    void close() {
        requireMain(); if (closed) return; closed = true;
        pending.clear(); bindings.clear();
        Throwable first = null;
        for (Map.Entry<String,Live> e : new ArrayList<>(live.entrySet())) {
            try { destroy(e.getKey(),e.getValue()); }
            catch (RuntimeException | Error problem) { if (first == null) first = problem; else first.addSuppressed(problem); }
        }
        if (first instanceof Error) throw (Error)first;
        if (first != null) throw (RuntimeException)first;
    }
    private static final class Binding {
        final Context owner;
        final ServiceConnection connection;
        final Intent intent;
        Live instance;
        Binding(Context owner, ServiceConnection connection, Intent intent) { this.owner=owner; this.connection=connection; this.intent=intent; }
    }
    private static final class Live {
        final Service service;
        final Intent intent;
        boolean created, bound;
        IBinder binder;
        int clients;
        Live(Service service, Intent intent) { this.service=service; this.intent=intent; }
    }
}
