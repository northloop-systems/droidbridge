package android.os;

import ddb.testing.Check;
import java.util.ArrayList;
import java.util.List;

final class HandlerTest {
    private static final List<String> EVENTS = new ArrayList<>();

    /** Dispatches all that is due. */
    private static void loop(Handler handler) {
        handler.post(() -> handler.getLooper().quit());
        Looper.loop();
    }

    static void messagesAreMadeInManyWays() {
        Looper.prepare();
        Handler handler = new Handler() {
            @Override public void handleMessage(Message message) { EVENTS.add(message.what + " " + message.arg1 + " " + message.arg2 + " " + message.obj); }
        };
        handler.obtainMessage().sendToTarget();
        handler.obtainMessage(1).sendToTarget();
        handler.obtainMessage(2, "a").sendToTarget();
        handler.obtainMessage(3, 4, 5).sendToTarget();
        handler.obtainMessage(6, 7, 8, "b").sendToTarget();
        handler.sendEmptyMessageDelayed(9, 0);
        handler.sendEmptyMessageAtTime(10, SystemClock.uptimeMillis());
        handler.sendMessageAtFrontOfQueue(handler.obtainMessage(11));
        loop(handler);
        Check.equal(List.of("11 0 0 null", "0 0 0 null", "1 0 0 null", "2 0 0 a", "3 4 5 null", "6 7 8 b", "9 0 0 null", "10 0 0 null"), EVENTS);
    }

    static void theCallbackComesBeforeTheHandler() {
        Looper.prepare();
        Handler handler = new Handler(message -> {
            EVENTS.add("callback " + message.what);
            return message.what == 1;
        }) {
            @Override public void handleMessage(Message message) { EVENTS.add("handler " + message.what); }
        };
        handler.sendEmptyMessage(1);
        handler.sendEmptyMessage(2);
        Handler async = Handler.createAsync(Looper.myLooper());
        async.sendEmptyMessage(3);
        loop(handler);
        Check.equal(List.of("callback 1", "callback 2", "handler 2"), EVENTS);
        Check.fails(NullPointerException.class, "callback", () -> Handler.createAsync(async.getLooper(), null));
        Check.fails(NullPointerException.class, "looper", () -> new Handler((Looper) null));
    }

    static void messagesHaveNames() {
        Looper.prepare();
        Handler handler = new Handler();
        Check.equal("0x1f", handler.getMessageName(handler.obtainMessage(31)));
        Runnable action = () -> { };
        Check.equal(action.getClass().getName(), handler.getMessageName(Message.obtain(handler, action)));
        handler.removeCallbacks(null);
        Check.that(!handler.hasCallbacks(null), "nothing is not there");
        Check.fails(NullPointerException.class, "message", () -> handler.sendMessage(null));
        Check.fails(NullPointerException.class, "callback", () -> handler.post(null));
    }

    static void messagesBelongToTheirSenderUntilSent() {
        Looper.prepare();
        Handler handler = new Handler();
        Message message = new Message();
        Check.that(message.getWhen() == 0 && message.peekData() == null && message.sendingUid == -1, "a new one");
        message.copyFrom(message);
        Bundle data = new Bundle();
        message.setData(data);
        Check.equal(data, message.peekData());
        Check.fails(NullPointerException.class, "message target", message::sendToTarget);
        message.setTarget(handler);
        Check.fails(IllegalStateException.class, "not queued", message::release);
        handler.sendMessageAtTime(message, 5);
        Check.equal(5L, message.getWhen());
        Check.fails(IllegalStateException.class, "already sent", () -> message.copyFrom(message));
        Check.fails(IllegalStateException.class, "already sent", () -> message.copyFrom(new Message()));
        Check.fails(IllegalStateException.class, "already sent", () -> message.setAsynchronous(true));
        loop(handler);
        Check.fails(IllegalStateException.class, "recycled", message::getData);
        Check.fails(IllegalStateException.class, "recycled", () -> message.setData(data));
        Check.fails(NullPointerException.class, "original", () -> Message.obtain((Message) null));
    }

    static void anAppCannotEndTheMainThread() {
        Looper.prepareMainLooper();
        Check.equal(Looper.myLooper(), Looper.getMainLooper());
        Check.fails(IllegalStateException.class, "", () -> Looper.getMainLooper().quit());
    }

    static void handlerThreadsRunThemselves() throws Exception {
        HandlerThread thread = new HandlerThread("own");
        Check.fails(IllegalStateException.class, "must be started", thread::run);
        thread.start();
        Thread.currentThread().interrupt();
        Check.that(thread.getLooper() != null && thread.quit(), "it waits for the looper all the same");
        Check.that(Thread.interrupted(), "and keeps the interrupt");
        Check.join(thread);
        Check.that(!thread.quit(), "it ended");
    }

    static void allClocksAreTheSame() {
        long before = SystemClock.elapsedRealtime();
        SystemClock.sleep(0);
        SystemClock.sleep(3);
        Check.that(SystemClock.elapsedRealtime() >= before + 3 && SystemClock.elapsedRealtimeNanos() >= (before + 3) * 1_000_000, "time goes on");
    }
}
