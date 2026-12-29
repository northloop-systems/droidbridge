import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.channels.FileChannel;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Pattern;

/**
 * What an ARM64 library says about itself. The name is null if it does not say it, and
 * besideItself is if it wants its libraries to be looked for in its own folder.
 */
record ElfLibrary(List<String> needed, String name, boolean besideItself) {
    static final long MAX_SIZE = 256L * 1024 * 1024;
    private static final Pattern FILE = Pattern.compile("lib[A-Za-z0-9_+.-]{1,96}\\.so");
    private static final int MAX_SEGMENTS = 64;
    private static final int MAX_ENTRIES = 4096;
    private static final int MAX_NEEDED = 16;
    private static final int MAX_TEXT = 128;

    private static final int HEADER_SIZE = 64;
    private static final int SEGMENT_SIZE = 56;
    private static final int ENTRY_SIZE = 16;
    private static final int MAGIC = 0x464c457f;
    private static final int SHARED_OBJECT = 3;
    private static final int AARCH64 = 183;
    private static final int PT_LOAD = 1;
    private static final int PT_DYNAMIC = 2;
    private static final int PT_INTERP = 3;
    private static final int DT_NULL = 0;
    private static final int DT_NEEDED = 1;
    private static final int DT_STRTAB = 5;
    private static final int DT_STRSZ = 10;
    private static final int DT_SONAME = 14;
    private static final int DT_RPATH = 15;
    private static final int DT_RUNPATH = 29;
    private static final long DT_DEPAUDIT = 0x6ffffefbL;
    private static final long DT_AUDIT = 0x6ffffefcL;
    private static final long DT_AUXILIARY = 0x7ffffffdL;
    private static final long DT_FILTER = 0x7fffffffL;

    private record Segment(long offset, long address, long size, long memory) { }

    /** If this can be the name of a library's file. */
    static boolean isFileName(String name) { return FILE.matcher(name).matches() && !name.contains(".."); }

    private static void require(boolean valid, String what) throws IOException {
        if (!valid) throw new IOException("ARM64 library: " + what);
    }
    private static boolean inside(long offset, long size, long limit) {
        return offset >= 0 && size >= 0 && offset <= limit && size <= limit - offset;
    }

    static ElfLibrary read(Path path) throws IOException {
        try (FileChannel file = FileChannel.open(path, StandardOpenOption.READ)) {
            long length = file.size();
            require(length >= HEADER_SIZE && length <= MAX_SIZE, "too small or too large");
            ByteBuffer header = read(file, 0, HEADER_SIZE);
            require(header.getInt(0) == MAGIC && header.get(4) == 2 && header.get(5) == 1 && header.get(6) == 1
                    && header.getShort(16) == SHARED_OBJECT && header.getShort(18) == AARCH64 && header.getInt(20) == 1
                    && header.getShort(52) == HEADER_SIZE, "not one");
            long at = header.getLong(32);
            int size = Short.toUnsignedInt(header.getShort(54)), count = Short.toUnsignedInt(header.getShort(56));
            require(at >= HEADER_SIZE && size == SEGMENT_SIZE && count > 0 && count <= MAX_SEGMENTS
                    && inside(at, (long) size * count, length), "damaged list of segments");
            return new Reader(file, length).read(read(file, at, size * count));
        }
    }

    private static ByteBuffer read(FileChannel file, long offset, int size) throws IOException {
        ByteBuffer buffer = ByteBuffer.allocate(size).order(ByteOrder.LITTLE_ENDIAN);
        while (buffer.hasRemaining()) require(file.read(buffer, offset + buffer.position()) > 0, "cut off");
        return buffer.flip();
    }

    private static final class Reader {
        private final FileChannel file;
        private final long length;
        private final List<Segment> loaded = new ArrayList<>();
        private final List<Long> needed = new ArrayList<>();
        private Segment dynamic;
        private long texts = -1;
        private long textsSize = -1;
        private long name = -1;
        private long searchPath = -1;

        Reader(FileChannel file, long length) {
            this.file = file;
            this.length = length;
        }

        ElfLibrary read(ByteBuffer segments) throws IOException {
            for (int at = 0; at < segments.limit(); at += SEGMENT_SIZE)
                segment(segments.getInt(at), new Segment(segments.getLong(at + 8), segments.getLong(at + 16),
                        segments.getLong(at + 32), segments.getLong(at + 40)));
            require(dynamic != null, "nothing for the linker");
            require(inFile(dynamic.address, dynamic.size) == dynamic.offset, "two places for the linker's part");
            entries(ElfLibrary.read(file, dynamic.offset, (int) dynamic.size));
            require(texts >= 0 && textsSize > 0, "no names");
            texts = inFile(texts, textsSize);

            List<String> names = new ArrayList<>();
            for (long reference : needed) {
                String library = text(reference);
                require(isFileName(library) && !names.contains(library), "invalid or repeated dependency");
                names.add(library);
            }
            String own = name < 0 ? null : text(name);
            require(own == null || isFileName(own), "invalid name");
            require(searchPath < 0 || text(searchPath).equals("$ORIGIN"), "looks for others in an unknown place");
            return new ElfLibrary(List.copyOf(names), own, searchPath >= 0);
        }

        private void segment(int kind, Segment segment) throws IOException {
            require(kind != PT_INTERP, "it is a program");
            require(inside(segment.offset, segment.size, length) && segment.address >= 0 && segment.memory >= segment.size
                    && segment.address <= Long.MAX_VALUE - segment.memory, "damaged segment");
            if (kind == PT_LOAD) {
                for (Segment other : loaded)
                    require(segment.memory == 0 || other.memory == 0 || segment.address + segment.memory <= other.address
                            || other.address + other.memory <= segment.address, "overlapping segments");
                loaded.add(segment);
            } else if (kind == PT_DYNAMIC) {
                require(dynamic == null && segment.size >= ENTRY_SIZE && segment.size % ENTRY_SIZE == 0
                        && segment.size / ENTRY_SIZE <= MAX_ENTRIES, "damaged part for the linker");
                dynamic = segment;
            }
        }

        private void entries(ByteBuffer entries) throws IOException {
            while (entries.hasRemaining()) {
                long tag = entries.getLong(), value = entries.getLong();
                if (tag == DT_NULL) return;
                if (tag == DT_NEEDED) {
                    require(needed.size() < MAX_NEEDED, "too many dependencies");
                    needed.add(value);
                } else if (tag == DT_STRTAB) texts = once(texts, value);
                else if (tag == DT_STRSZ) textsSize = once(textsSize, value);
                else if (tag == DT_SONAME) name = once(name, value);
                else if (tag == DT_RPATH || tag == DT_RUNPATH) searchPath = once(searchPath, value);
                else require(tag != DT_DEPAUDIT && tag != DT_AUDIT && tag != DT_AUXILIARY && tag != DT_FILTER, "unusual dependency");
            }
            throw new IOException("ARM64 library: endless part for the linker");
        }
        private static long once(long before, long value) throws IOException {
            require(before < 0 && value >= 0, "repeated or invalid entry for the linker");
            return value;
        }

        /** Where in the file something is that is loaded to an address. */
        private long inFile(long address, long size) throws IOException {
            long found = -1;
            for (Segment segment : loaded) {
                if (address < segment.address || !inside(address - segment.address, size, segment.size)) continue;
                require(found < 0, "two places for one address");
                found = segment.offset + (address - segment.address);
            }
            require(found >= 0, "address that is not loaded");
            return found;
        }

        private String text(long offset) throws IOException {
            require(offset >= 0 && offset < textsSize, "name outside of the names");
            ByteBuffer bytes = ElfLibrary.read(file, texts + offset, (int) Math.min(MAX_TEXT + 1, textsSize - offset));
            StringBuilder text = new StringBuilder();
            while (bytes.hasRemaining()) {
                byte next = bytes.get();
                if (next == 0) return text.toString();
                require(next >= ' ' && next < 127, "invalid character in a name");
                text.append((char) next);
            }
            throw new IOException("ARM64 library: name too long or cut off");
        }
    }
}
