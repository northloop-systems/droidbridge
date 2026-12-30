package android.os;

import android.app.ActivityManager;
import ddb.runtime.TestApp;
import ddb.testing.Check;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;

final class SmallOsTest {
    static void languagesAreInOrder() {
        LocaleList list = LocaleList.forLanguageTags("de-AT,en-US");
        Check.equal(List.of(2, "de-AT,en-US", 1, -1, Locale.US), List.of(list.size(), list.toLanguageTags(), list.indexOf(Locale.US), list.indexOf(Locale.FRANCE), list.getFirstMatch(new String[] {"fr", "en"})));
        Check.equal(list.get(0), list.getFirstMatch(new String[] {"fr"}));
        Check.equal(null, list.get(2));
        Check.that(LocaleList.forLanguageTags("").isEmpty() && LocaleList.forLanguageTags(null).equals(LocaleList.getEmptyLocaleList()), "none");
        Check.equal(new LocaleList(Locale.getDefault()), LocaleList.getDefault());
        LocaleList.setDefault(list);
        Check.equal(list.get(0), Locale.getDefault());
        Check.that(LocaleList.getAdjustedDefault() == list, "as it was set");
        Check.fails(IllegalArgumentException.class, "empty", () -> LocaleList.setDefault(new LocaleList()));
    }

    static void thereIsRoomForFiles() {
        StatFs room = new StatFs(System.getProperty("ddb.testData"));
        Check.that(room.getTotalBytes() > 0 && room.getFreeBytes() <= room.getTotalBytes() && room.getAvailableBytes() <= room.getFreeBytes(), "it fits");
        Check.equal(List.of(room.getTotalBytes() / 4096, (int) Math.min(Integer.MAX_VALUE, room.getTotalBytes() / 4096)), List.of(room.getBlockCountLong(), room.getBlockCount()));
        Check.fails(IllegalArgumentException.class, "Invalid path: /none", () -> room.restat("/none"));
    }

    static void settingsThatAreNotThereGiveTheAppsOwnAnswer() {
        Check.equal(List.of("", "mine", "", Build.MODEL, Build.MODEL), List.of(SystemProperties.get("ro.none"), SystemProperties.get("ro.none", "mine"), SystemProperties.get("ro.none", null), SystemProperties.get("ro.product.model"), SystemProperties.get("ro.product.model", "mine")));
        Check.equal(List.of(35, 7, 35L, 7L), List.of(SystemProperties.getInt("ro.build.version.sdk", 7), SystemProperties.getInt("ro.none", 7), SystemProperties.getLong("ro.build.version.sdk", 7), SystemProperties.getLong("ro.none", 7)));
        Check.that(SystemProperties.getBoolean("ro.none", true) && !SystemProperties.getBoolean("ro.none", false), "the app's own");
        Check.fails(RuntimeException.class, "cannot change", () -> SystemProperties.set("ro.none", "1"));
    }

    static void memoryComesFromTheReport() {
        ActivityManager.MemoryInfo info = new ActivityManager.MemoryInfo();
        ActivityManager.ddbRead("MemTotal:       1000 kB\nMemFree: 1 kB\nMemAvailable:    40 kB\n", info);
        Check.equal(List.of(1024000L, 40960L, 51200L, true), List.of(info.totalMem, info.availMem, info.threshold, info.lowMemory));
    }

    private static class Task extends AsyncTask<Integer, Integer, String> {
        final List<Object> events;
        Task(List<Object> events) { this.events = events; }
        @Override protected void onPreExecute() { events.add("before"); }
        @Override protected String doInBackground(Integer... values) {
            Check.that(Looper.myLooper() != Looper.getMainLooper(), "on another thread");
            publishProgress(values[0] + 1);
            return "result " + values.length;
        }
        @Override protected void onProgressUpdate(Integer... values) { events.add(values[0]); }
        @Override protected void onPostExecute(String result) { events.add(result); }
        @Override protected void onCancelled() { events.add("cancelled"); }
    }
    static void tasksComeBackToTheMainThread() throws Exception {
        TestApp.start();
        List<Object> events = new ArrayList<>();
        Task task = new Task(events);
        Check.equal(AsyncTask.Status.PENDING, task.getStatus());
        task.execute(1, 2);
        Check.equal("result 2", task.get());
        Looper.ddbLoopUntil(() -> task.getStatus() == AsyncTask.Status.FINISHED);
        Check.equal(Arrays.asList("before", 2, "result 2"), events);
        Check.fails(IllegalStateException.class, "executed already", () -> task.execute(1));

        events.clear();
        Task cancelled = new Task(events);
        cancelled.cancel(true);
        cancelled.execute(1);
        Looper.ddbLoopUntil(() -> events.contains("cancelled"));
        Check.that(cancelled.isCancelled() && !events.contains(2), "it did nothing");
    }
    static void aFailureInTheBackgroundIsShown() {
        TestApp.start();
        new AsyncTask<Void, Void, Void>() {
            @Override protected Void doInBackground(Void... values) { throw new ArithmeticException("in the app"); }
        }.execute();
        Check.equal("in the app", Check.fails(RuntimeException.class, "doInBackground", () -> Looper.ddbLoopUntil(() -> false)).getCause().getMessage());
    }
    static void serialTasksAreInOrder() {
        List<Integer> order = java.util.Collections.synchronizedList(new ArrayList<>());
        for (int i = 0; i < 50; i++) {
            int number = i;
            AsyncTask.execute(() -> order.add(number));
        }
        Check.await(() -> order.size() == 50, "all of them ran");
        for (int i = 0; i < 50; i++) Check.equal(i, order.get(i));
    }
}
