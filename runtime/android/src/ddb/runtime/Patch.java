package ddb.runtime;

import java.io.IOException;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.ArrayDeque;
import java.util.Deque;
import java.util.concurrent.SynchronousQueue;
import java.util.function.Consumer;

/**
 * A patch for one app, which its launcher gives along (docs/patches.md). DroidBridge itself changes
 * no app. All of its functions are called between frames, on the thread that makes these.
 */
final class Patch {
    /** The functions of the app's side. */
    interface Code {
        /** Returns why not, or null. */
        String load();
        /** Or 0. */
        long find(String name);
        /** The kinds are those of {@link Calls#c}. */
        long call(long function, String kinds, long... values);
        /** Memory that both sides see, and where it is. */
        ByteBuffer memory(int size);
        long place(ByteBuffer memory);
    }

    /** Pieces of what it says are at most this long. */
    private static final int LONGEST = 1 << 14;
    /** So many frames after a key the app has the text that is in a field. */
    private static final int FRAMES_TO_SUBMIT = 2;
    private static final int NO_KEY = -1;

    private static volatile Patch current;

    private static final class Key {
        final int code;
        final int meta;
        final boolean typing;
        /** Hears whether the app should not see it. */
        final Consumer<Boolean> then;

        Key(int code, int meta, boolean typing, Consumer<Boolean> then) {
            this.code = code;
            this.meta = meta;
            this.typing = typing;
            this.then = then;
        }
    }

    private final Code code;
    private final Path output;
    private final Deque<Key> keys = new ArrayDeque<>();
    private int[] size;
    private Consumer<Boolean> submitted;
    private int framesLeft;

    /** The engine gets ready in its first frame. Before that, a patch would find nothing. */
    private boolean ready;
    private boolean started;
    private boolean works;
    private long frame, key, submit, resize, say, window;
    /** Takes a piece only when the one before is gone. Null if nobody listens. */
    private SynchronousQueue<byte[]> speech;
    private ByteBuffer room;
    /** What the last call said, while it still has to wait. */
    private byte[] waiting;

    Patch(Code code, Path output) {
        this.code = code;
        this.output = output;
    }

    static void use(Patch patch) { current = patch; }
    /** Or null, as most apps have none. */
    static Patch current() { return current; }

    static Patch inside(Path folder) {
        Path file = folder.resolve("patch.so");
        if (!Files.exists(file)) return null;
        return new Patch(new Code() {
            @Override public String load() { return Calls.load(file.toString()); }
            @Override public long find(String name) { return Calls.address(name + "\0"); }
            @Override public long call(long function, String kinds, long... values) { return Calls.c(function, kinds, values); }
            @Override public ByteBuffer memory(int size) { return SharedMemory.allocateDirect(size); }
            @Override public long place(ByteBuffer memory) { return Calls.place(memory); }
        }, folder.resolve("output"));
    }

    /** Before each frame, on the thread that makes it. */
    static void beforeFrame() {
        Patch patch = current;
        if (patch == null) return;
        try {
            patch.frame();
        } catch (RuntimeException failure) {
            System.err.println("DDB the patch does not work any more: " + failure);
            current = null;
            patch.letGo();
        }
    }

    void frame() {
        if (!ready) {
            ready = true;
            return;
        }
        if (!started) start();
        if (!works) return;
        answerKeys();
        submit();
        int[] wanted;
        synchronized (this) {
            wanted = size;
            size = null;
        }
        if (wanted != null) resize(wanted[0], wanted[1]);
        if (frame != 0) code.call(frame, "");
        speak();
    }

    private void start() {
        started = true;
        String why = code.load();
        if (why != null) {
            System.err.println("DDB the app's patch does not load: " + why);
            current = null;
            letGo();
            return;
        }
        System.err.println("DDB the app's patch is loaded");
        frame = code.find("ddb_patch_frame");
        key = code.find("ddb_patch_key");
        submit = code.find("ddb_patch_submit");
        resize = code.find("ddb_patch_resize");
        say = code.find("ddb_patch_output");
        window = code.find("ddb_window_resize");
        if (say != 0) listen();
        works = true;
    }

    /**
     * A key goes down. What comes after is only done once the patch has decided. For what else has to
     * stay in the order of the keys, there is {@link #after}.
     */
    void key(int number, int meta, boolean typing, Consumer<Boolean> then) { add(new Key(number, meta, typing, then)); }
    void after(Runnable then) { add(new Key(NO_KEY, 0, false, hidden -> then.run())); }
    private void add(Key each) {
        synchronized (keys) { keys.add(each); }
        // It may have ended meanwhile.
        if (current != this) letGo();
    }
    private Key next() { synchronized (keys) { return keys.poll(); } }
    private void letGo() { for (Key each = next(); each != null; each = next()) each.then.accept(false); }
    private void answerKeys() {
        for (Key each = next(); each != null; each = next())
            each.then.accept(key != 0 && each.code != NO_KEY && code.call(key, "III", each.code, each.meta, each.typing ? 1 : 0) != 0);
    }

    /** Enter in a text field. Tells whether the field should stay open for more, once the app has the text. */
    synchronized void submit(Consumer<Boolean> then) {
        submitted = then;
        framesLeft = FRAMES_TO_SUBMIT;
    }
    private void submit() {
        Consumer<Boolean> then;
        synchronized (this) {
            if (submitted == null || framesLeft-- > 0) return;
            then = submitted;
            submitted = null;
        }
        then.accept(submit != 0 && (int) code.call(submit, "") != 0);
    }

    /** The user gave the window another size. Without a patch for it, the picture is only scaled. */
    synchronized void resize(int[] to) { size = to; }
    private void resize(int width, int height) {
        if (resize == 0 || window == 0 || (int) code.call(window, "II", width, height) != 0) return;
        code.call(resize, "II", width, height);
    }

    private void listen() {
        OutputStream to;
        try {
            to = Files.newOutputStream(output, StandardOpenOption.WRITE);
        } catch (IOException missing) {
            return;
        }
        room = code.memory(LONGEST);
        speech = new SynchronousQueue<>();
        SynchronousQueue<byte[]> from = speech;
        Thread speaker = new Thread(() -> {
            try (OutputStream out = to) {
                while (true) out.write(from.take());
            } catch (IOException | InterruptedException ended) {
                // Then nobody takes the next piece, and the patch is not asked for more.
            }
        }, "ddb-patch-output");
        speaker.setDaemon(true);
        speaker.start();
    }
    private void speak() {
        if (speech == null) return;
        if (waiting == null) {
            int length = (int) Math.min(LONGEST, code.call(say, "PJ", code.place(room), LONGEST));
            if (length <= 0) return;
            waiting = new byte[length];
            ((java.nio.Buffer) room).clear();
            room.get(waiting);
        }
        if (speech.offer(waiting)) waiting = null;
    }
}
