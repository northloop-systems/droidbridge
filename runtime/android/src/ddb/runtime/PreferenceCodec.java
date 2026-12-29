package ddb.runtime;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;

/** DroidBridge's own file format for preferences: a mark, and then for each its key, a letter for its type and its value. */
final class PreferenceCodec {
    private static final int MARK = 0x44444201;

    private PreferenceCodec() { }

    static Map<String, Object> read(DataInputStream in) throws IOException {
        if (in.readInt() != MARK) throw new IOException("not a file of preferences");
        Map<String, Object> values = new HashMap<>();
        for (int left = count(in); left > 0; left--)
            if (values.put(text(in), value(in)) != null) throw new IOException("repeated preference");
        if (in.read() != -1) throw new IOException("more than the preferences");
        return values;
    }

    private static Object value(DataInputStream in) throws IOException {
        int type = in.readUnsignedByte();
        switch (type) {
            case 's': return text(in);
            case 'i': return in.readInt();
            case 'l': return in.readLong();
            case 'f': return in.readFloat();
            case 't': return true;
            case 'b': return false;
            case 'S':
                Set<String> texts = new HashSet<>();
                for (int left = count(in); left > 0; left--) texts.add(text(in));
                return Collections.unmodifiableSet(texts);
            default: throw new IOException("preference of type " + type);
        }
    }

    private static int count(DataInputStream in) throws IOException {
        int count = in.readInt();
        if (count < 0) throw new IOException("negative length");
        return count;
    }

    /** Java's own way of writing text only goes up to 64 KB. */
    private static String text(DataInputStream in) throws IOException {
        StringBuilder text = new StringBuilder();
        for (int left = count(in); left > 0; left--) text.append(in.readChar());
        return text.toString();
    }

    static void write(DataOutputStream out, Map<String, Object> values) throws IOException {
        out.writeInt(MARK);
        out.writeInt(values.size());
        for (Map.Entry<String, Object> entry : values.entrySet()) {
            write(out, entry.getKey());
            write(out, entry.getValue());
        }
    }

    private static void write(DataOutputStream out, Object value) throws IOException {
        if (value instanceof String) {
            out.writeByte('s');
            write(out, (String) value);
        } else if (value instanceof Integer) {
            out.writeByte('i');
            out.writeInt((Integer) value);
        } else if (value instanceof Long) {
            out.writeByte('l');
            out.writeLong((Long) value);
        } else if (value instanceof Float) {
            out.writeByte('f');
            out.writeFloat((Float) value);
        } else if (value instanceof Boolean) {
            out.writeByte((Boolean) value ? 't' : 'b');
        } else {
            Set<?> texts = (Set<?>) value;
            out.writeByte('S');
            out.writeInt(texts.size());
            for (Object text : texts) write(out, (String) text);
        }
    }

    private static void write(DataOutputStream out, String text) throws IOException {
        out.writeInt(text.length());
        out.writeChars(text);
    }
}
