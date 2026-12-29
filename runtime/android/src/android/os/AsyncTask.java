package android.os;

import java.util.ArrayDeque;
import java.util.Queue;
import java.util.concurrent.Callable;
import java.util.concurrent.CancellationException;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Executor;
import java.util.concurrent.FutureTask;
import java.util.concurrent.SynchronousQueue;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.concurrent.atomic.AtomicInteger;

/** Work for another thread, whose result comes back to the main one. */
public abstract class AsyncTask<Params, Progress, Result> {
    public enum Status { PENDING, RUNNING, FINISHED }

    private static final int MOST_THREADS = 64;
    private static final AtomicInteger NUMBER = new AtomicInteger(1);
    public static final Executor THREAD_POOL_EXECUTOR = pool();
    /** One after the other. */
    public static final Executor SERIAL_EXECUTOR = new Serial();

    private static final class Serial implements Executor {
        private final Queue<Runnable> waiting = new ArrayDeque<>();
        private Runnable active;

        @Override public synchronized void execute(Runnable work) {
            waiting.add(() -> {
                try {
                    work.run();
                } finally {
                    next();
                }
            });
            if (active == null) next();
        }
        private synchronized void next() {
            active = waiting.poll();
            if (active != null) THREAD_POOL_EXECUTOR.execute(active);
        }
    }
    private static Executor pool() {
        return new ThreadPoolExecutor(1, MOST_THREADS, 3, TimeUnit.SECONDS, new SynchronousQueue<>(), work -> {
            Thread thread = new Thread(work, "AsyncTask #" + NUMBER.getAndIncrement());
            thread.setDaemon(true);
            return thread;
        }, new ThreadPoolExecutor.CallerRunsPolicy());
    }

    private final Handler main = new Handler(Looper.getMainLooper());
    private volatile Status status = Status.PENDING;
    private Params[] given;
    private final Callable<Result> work = () -> doInBackground(given);
    private final FutureTask<Result> task = new FutureTask<Result>(work) {
        @Override protected void done() { main.post(AsyncTask.this::finish); }
    };

    private void finish() {
        Result result = null;
        boolean cancelled = isCancelled();
        try {
            if (!cancelled) result = task.get();
        } catch (InterruptedException | CancellationException stopped) {
            cancelled = true;
        } catch (ExecutionException failure) {
            throw new RuntimeException("An error occurred while executing doInBackground()", failure.getCause());
        }
        if (cancelled) onCancelled(result);
        else onPostExecute(result);
        status = Status.FINISHED;
    }

    @SuppressWarnings("unchecked") protected abstract Result doInBackground(Params... values);
    protected void onPreExecute() { }
    protected void onPostExecute(Result result) { }
    @SuppressWarnings("unchecked") protected void onProgressUpdate(Progress... values) { }
    protected void onCancelled(Result result) { onCancelled(); }
    protected void onCancelled() { }

    @SuppressWarnings("varargs")
    @SafeVarargs public final AsyncTask<Params, Progress, Result> execute(Params... values) { return executeOnExecutor(SERIAL_EXECUTOR, values); }
    @SuppressWarnings("varargs") // Only the app's own code gets them.
    @SafeVarargs public final AsyncTask<Params, Progress, Result> executeOnExecutor(Executor executor, Params... values) {
        if (status != Status.PENDING) throw new IllegalStateException("Cannot execute task: it was executed already");
        status = Status.RUNNING;
        onPreExecute();
        given = values;
        executor.execute(task);
        return this;
    }
    public static void execute(Runnable work) { SERIAL_EXECUTOR.execute(work); }

    @SuppressWarnings("varargs")
    @SafeVarargs protected final void publishProgress(Progress... values) {
        if (!isCancelled()) main.post(() -> onProgressUpdate(values));
    }
    public final Status getStatus() { return status; }
    public final boolean isCancelled() { return task.isCancelled(); }
    public final boolean cancel(boolean interrupt) { return task.cancel(interrupt); }
    public final Result get() throws InterruptedException, ExecutionException { return task.get(); }
    public final Result get(long time, TimeUnit unit) throws InterruptedException, ExecutionException, TimeoutException { return task.get(time, unit); }
}
