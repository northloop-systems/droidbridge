package android.app;

import android.content.Context;
import android.content.pm.ConfigurationInfo;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.List;

/** What runs, which here is only the app, and how much memory there is. */
public class ActivityManager {
    private static final int GLES_3_0 = 0x30000;
    private static final int LARGE = 512;

    /** In bytes. */
    public static class MemoryInfo {
        public long availMem;
        public long totalMem;
        public long threshold;
        public long advertisedMem;
        public boolean lowMemory;
    }

    public static class RunningAppProcessInfo {
        public static final int IMPORTANCE_FOREGROUND = 100;

        public String processName;
        public int pid;
        public int uid;
        public String[] pkgList;
        public int importance = IMPORTANCE_FOREGROUND;
        public int lastTrimLevel;

        public RunningAppProcessInfo() { }
        public RunningAppProcessInfo(String name, int process, String[] packages) {
            processName = name;
            pid = process;
            pkgList = packages;
        }
    }

    private final Context context;

    ActivityManager(Context context) { this.context = context; }

    public void getMemoryInfo(MemoryInfo out) {
        String report;
        try {
            report = new String(Files.readAllBytes(Paths.get("/proc/meminfo")), StandardCharsets.US_ASCII);
        } catch (IOException absent) {
            throw new IllegalStateException("cannot tell how much memory there is", absent);
        }
        ddbRead(report, out);
    }

    public static void ddbRead(String report, MemoryInfo out) {
        out.totalMem = size(report, "MemTotal:");
        out.advertisedMem = out.totalMem;
        out.availMem = size(report, "MemAvailable:");
        out.threshold = out.totalMem / 20;
        out.lowMemory = out.availMem < out.threshold;
    }
    private static long size(String report, String name) {
        for (String line : report.split("\n"))
            if (line.startsWith(name)) return Long.parseLong(line.substring(name.length()).trim().split(" ")[0]) * 1024;
        throw new IllegalStateException("no " + name + " in the memory report");
    }

    /** In megabytes. */
    public int getMemoryClass() { return LARGE / 2; }
    public int getLargeMemoryClass() { return LARGE; }
    public boolean isLowRamDevice() { return false; }
    public boolean isBackgroundRestricted() { return false; }

    public ConfigurationInfo getDeviceConfigurationInfo() {
        ConfigurationInfo info = new ConfigurationInfo();
        info.reqGlEsVersion = GLES_3_0;
        return info;
    }

    private static void describe(RunningAppProcessInfo out, Context context) {
        out.processName = context == null ? android.os.Process.myProcessName() : context.getApplicationInfo().processName;
        out.pid = android.os.Process.myPid();
        out.uid = android.os.Process.myUid();
        out.importance = RunningAppProcessInfo.IMPORTANCE_FOREGROUND;
        if (context != null) out.pkgList = new String[] {context.getPackageName()};
    }
    public static void getMyMemoryState(RunningAppProcessInfo out) { describe(out, null); }
    public List<RunningAppProcessInfo> getRunningAppProcesses() {
        RunningAppProcessInfo own = new RunningAppProcessInfo();
        describe(own, context);
        List<RunningAppProcessInfo> all = new ArrayList<>();
        all.add(own);
        return all;
    }

    // Nothing of this is kept, which Android says with empty lists.
    public List<AppTask> getAppTasks() { return new ArrayList<>(); }
    public List<RunningTaskInfo> getRunningTasks(int most) { return new ArrayList<>(); }
    public List<RecentTaskInfo> getRecentTasks(int most, int flags) { return new ArrayList<>(); }
    public List<RunningServiceInfo> getRunningServices(int most) { return new ArrayList<>(); }
    public List<ApplicationExitInfo> getHistoricalProcessExitReasons(String app, int process, int most) { return new ArrayList<>(); }
    public List<ApplicationStartInfo> getHistoricalProcessStartReasons(int most) { return new ArrayList<>(); }
    public List<ProcessErrorStateInfo> getProcessesInErrorState() { return null; }

    public static boolean isUserAMonkey() { return false; }
    public static boolean isRunningInTestHarness() { return false; }

    public static class AppTask { AppTask() { } }
    public static class RunningTaskInfo extends TaskInfo { }
    public static class RecentTaskInfo extends TaskInfo { }
    public static class RunningServiceInfo { }
    public static class ProcessErrorStateInfo { }
}
