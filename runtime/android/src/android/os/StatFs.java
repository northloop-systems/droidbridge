package android.os;

import java.io.IOException;
import java.nio.file.FileStore;
import java.nio.file.Files;
import java.nio.file.Paths;

/** How much room there is where a file is. */
public class StatFs {
    private static final int BLOCK = 4096;
    private long total;
    private long free;
    private long usable;

    public StatFs(String path) { read(path); }
    public void restat(String path) { read(path); }

    private void read(String path) {
        try {
            FileStore place = Files.getFileStore(Paths.get(path));
            total = place.getTotalSpace();
            free = place.getUnallocatedSpace();
            usable = place.getUsableSpace();
        } catch (IOException missing) {
            throw new IllegalArgumentException("Invalid path: " + path, missing);
        }
    }

    public long getBlockSizeLong() { return BLOCK; }
    public long getBlockCountLong() { return total / BLOCK; }
    public long getFreeBlocksLong() { return free / BLOCK; }
    public long getAvailableBlocksLong() { return usable / BLOCK; }
    public long getTotalBytes() { return total; }
    public long getFreeBytes() { return free; }
    public long getAvailableBytes() { return usable; }
    // As many as fit, which apps from before large disks ask for.
    public int getBlockSize() { return BLOCK; }
    public int getBlockCount() { return (int) Math.min(Integer.MAX_VALUE, getBlockCountLong()); }
    public int getFreeBlocks() { return (int) Math.min(Integer.MAX_VALUE, getFreeBlocksLong()); }
    public int getAvailableBlocks() { return (int) Math.min(Integer.MAX_VALUE, getAvailableBlocksLong()); }
}
