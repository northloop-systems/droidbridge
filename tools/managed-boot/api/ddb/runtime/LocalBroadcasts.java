package ddb.runtime;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/** Same-package, action-only dynamic receiver registry. No exported or system dispatch. */
final class LocalBroadcasts {
    private static final int LIMIT = 32;
    private final StartupProfile profile;
    private final ClassLoader loader;
    private final Handler queue = new Handler(Looper.getMainLooper());
    private final List<Registration> registrations = new ArrayList<>();
    private final ArrayDeque<Delivery> pending = new ArrayDeque<>();
    private boolean scheduled, dispatching, closed, failed;
    LocalBroadcasts(StartupProfile profile, ClassLoader loader) { this.profile = profile; this.loader = loader; }
    private static void requireMain() {
        if (Looper.myLooper() == null || Looper.myLooper() != Looper.getMainLooper())
            throw new IllegalStateException("local broadcasts require main Looper");
    }
    private void check() { requireMain(); if (closed || failed) throw new IllegalStateException("local broadcasts unavailable"); }
    private void localAction(String action) {
        if (action == null || action.length() > 256 || !action.startsWith(profile.packageName + ".")
                || action.length() == profile.packageName.length() + 1 || !action.matches("[A-Za-z0-9_.]+")
                || action.startsWith("android.") || action.startsWith("com.android.")) throw new IllegalArgumentException("app-namespaced local action required");
    }
    Intent register(Context owner, BroadcastReceiver receiver, IntentFilter input, String permission, Handler scheduler, int flags) {
        check();
        if (receiver == null) throw new UnsupportedOperationException("sticky receiver queries unavailable");
        if (flags != Context.RECEIVER_NOT_EXPORTED || permission != null || scheduler != null)
            throw new UnsupportedOperationException("only explicit non-exported local main-Looper receivers supported");
        if (receiver.getClass().getClassLoader() != loader) throw new IllegalArgumentException("receiver must be app-owned");
        IntentFilter filter = new IntentFilter(Objects.requireNonNull(input));
        if (filter.countActions() == 0) throw new IllegalArgumentException("empty local broadcast filter");
        for (int i = 0; i < filter.countActions(); i++) localAction(filter.getAction(i));
        if (registrations.size() == LIMIT) throw new IllegalStateException("local receiver limit");
        for (Registration r : registrations) if (r.owner == owner && r.receiver == receiver)
            throw new IllegalArgumentException("duplicate receiver registration");
        registrations.add(new Registration(owner, receiver, filter));
        return null; // ordinary non-sticky registration does not return an Intent
    }
    void unregister(Context owner, BroadcastReceiver receiver) {
        check(); Objects.requireNonNull(receiver);
        for (Registration r : new ArrayList<>(registrations)) if (r.owner == owner && r.receiver == receiver) {
            registrations.remove(r); return;
        }
        throw new IllegalArgumentException("receiver not registered for this owner");
    }
    void send(Intent input, String permission) {
        check();
        if (permission != null) throw new UnsupportedOperationException("permissioned broadcasts unavailable");
        Intent intent = new Intent(Objects.requireNonNull(input));
        validate(intent);
        List<Registration> matches = new ArrayList<>();
        for (Registration r : registrations) if (r.filter.hasAction(intent.getAction())) matches.add(r);
        if (matches.isEmpty()) return;
        if (pending.size() == LIMIT) throw new IllegalStateException("local broadcast queue limit");
        Delivery delivery = new Delivery(intent,matches);
        pending.addLast(delivery);
        if (!scheduled) {
            scheduled = true;
            if (!queue.post(() -> { scheduled = false; if (!closed) drain(); })) {
                pending.removeLast(); scheduled = false;
                throw new IllegalStateException("local broadcast queue closed");
            }
        }
    }
    private void validate(Intent intent) {
        localAction(intent.getAction());
        if (!profile.packageName.equals(intent.getPackage()) || intent.getComponent() != null
                || intent.getData() != null || intent.getType() != null || intent.getCategories() != null || intent.getFlags() != 0)
            throw new UnsupportedOperationException("only explicitly package-scoped action and scalar extras broadcasts supported");
        Bundle extras = intent.getExtras();
        if (extras != null) {
            if (extras.size() > 128) throw new IllegalArgumentException("local broadcast extras count limit");
            int characters = 0;
            for (String key : extras.keySet()) {
                String value = extras.getString(key);
                if (key != null && key.length() > 256 || value != null && value.length() > 4096)
                    throw new IllegalArgumentException("local broadcast extra length limit");
                characters += (key == null ? 0 : key.length()) + (value == null ? 0 : value.length());
                if (characters > 65536) throw new IllegalArgumentException("local broadcast extras character limit");
            }
        }
    }
    void drain() {
        check();
        if (dispatching) throw new IllegalStateException("recursive local broadcast dispatch");
        dispatching = true;
        try {
            for (int i = 0; !pending.isEmpty(); i++) {
                if (i == LIMIT * 4) throw new IllegalStateException("local broadcast dispatch limit");
                Delivery delivery = pending.removeFirst();
                validate(delivery.intent);
                for (Registration r : delivery.matches) {
                    if (registrations.contains(r)) r.receiver.onReceive(r.owner,new Intent(delivery.intent));
                }
            }
        } catch (RuntimeException | Error e) { failed = true; throw e; }
        finally { dispatching = false; }
    }
    void retire(Context owner) { requireMain(); registrations.removeIf(r -> r.owner == owner); }
    void close() { requireMain(); closed = true; registrations.clear(); pending.clear(); }
    private static final class Registration {
        final Context owner;
        final BroadcastReceiver receiver;
        final IntentFilter filter;
        Registration(Context owner, BroadcastReceiver receiver, IntentFilter filter) { this.owner=owner; this.receiver=receiver; this.filter=filter; }
    }
    private static final class Delivery {
        final Intent intent;
        final List<Registration> matches;
        Delivery(Intent intent, List<Registration> matches) { this.intent=intent; this.matches=matches; }
    }
}
