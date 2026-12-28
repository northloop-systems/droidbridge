package ddb.runtime;

import java.io.*;
import java.util.*;

/** Versioned private format. No Java object deserialization or modified UTF length limit. */
final class PreferenceCodec {
    private static final int MAGIC = 0x44444201;

    private static int count(DataInputStream in) throws IOException {
        int n = in.readInt();
        if (n < 0) throw new IOException("negative preference length");
        return n;
    }

    private static String string(DataInputStream in) throws IOException {
        StringBuilder value = new StringBuilder();
        for (int n = count(in); n > 0; n--) value.append(in.readChar());
        return value.toString();
    }

    private static void string(DataOutputStream out, String value) throws IOException {
        out.writeInt(value.length());
        out.writeChars(value);
    }

    static Map<String, Object> read(DataInputStream in) throws IOException {
        if (in.readInt() != MAGIC) throw new IOException("invalid preferences header");
        Map<String, Object> values = new HashMap<>();
        for (int n = count(in); n > 0; n--) {
            String key = string(in);
            Object value;
            switch (in.readUnsignedByte()) {
                case 's': value = string(in); break;
                case 'i': value = in.readInt(); break;
                case 'l': value = in.readLong(); break;
                case 'f': value = in.readFloat(); break;
                case 't': value = true; break;
                case 'b': value = false; break;
                case 'S':
                    Set<String> set = new HashSet<>();
                    for (int size = count(in); size > 0; size--) set.add(string(in));
                    value = Collections.unmodifiableSet(set);
                    break;
                default: throw new IOException("invalid preference type");
            }
            if (values.put(key, value) != null) throw new IOException("duplicate preference");
        }
        if (in.read() != -1) throw new IOException("trailing preference data");
        return values;
    }

    static void write(DataOutputStream out, Map<String, Object> values) throws IOException {
        out.writeInt(MAGIC);
        out.writeInt(values.size());
        for (Map.Entry<String, Object> entry : values.entrySet()) {
            string(out, entry.getKey());
            Object v = entry.getValue();
            if (v instanceof String) { out.writeByte('s'); string(out, (String) v); }
            else if (v instanceof Integer) { out.writeByte('i'); out.writeInt((Integer) v); }
            else if (v instanceof Long) { out.writeByte('l'); out.writeLong((Long) v); }
            else if (v instanceof Float) { out.writeByte('f'); out.writeFloat((Float) v); }
            else if (v instanceof Boolean) out.writeByte((Boolean) v ? 't' : 'b');
            else {
                out.writeByte('S');
                Set<?> set = (Set<?>) v;
                out.writeInt(set.size());
                for (Object item : set) string(out, (String) item);
            }
        }
    }
}
