package ddb.runtime;

import ddb.testing.Check;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.util.HexFormat;
import java.util.Map;
import java.util.Set;

final class PreferenceCodecTest {
    private static Map<String, Object> read(byte[] bytes) throws IOException {
        return PreferenceCodec.read(new DataInputStream(new ByteArrayInputStream(bytes)));
    }
    private static byte[] write(Map<String, Object> values) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        PreferenceCodec.write(new DataOutputStream(bytes), values);
        return bytes.toByteArray();
    }

    static void allTypesComeBack() throws Exception {
        Map<String, Object> all = Map.of("text", "a\0\uD83D\uDE00", "empty", "", "int", -1, "long", Long.MIN_VALUE, "float", 1.5f, "yes", true, "no", false,
                "set", Set.of("a", "b"), "none", Set.of(), "large", "x".repeat(70_000));
        Check.equal(all, read(write(all)));
        Check.equal(Map.of(), read(write(Map.of())));
    }

    /** Files that are on people's disks must stay readable. */
    static void theFormatStays() throws Exception {
        Check.equal("4444420100000001" + "0000000100" + "6b" + "6900000005", HexFormat.of().formatHex(write(Map.of("k", 5))));
        for (String[] each : new String[][] {{"62", "false"}, {"74", "true"}, {"6c0000000000000005", "5"}, {"663fc00000", "1.5"}, {"73000000010061", "a"}, {"5300000001000000010061", "[a]"}})
            Check.equal(each[1], read(HexFormat.of().parseHex("444442010000000100000001006b" + each[0])).get("k").toString());
    }

    static void refusesDamagedFiles() throws Exception {
        byte[] good = write(Map.of("k", Set.of("a")));
        for (int length = 0; length < good.length; length++) {
            byte[] part = java.util.Arrays.copyOf(good, length);
            Check.fails(EOFException.class, "", () -> read(part));
        }
        String[][] wrong = {{"4444420000000000", "not a file of preferences"}, {"44444201ffffffff", "negative length"}, {"444442010000000000", "more than"},
                {"444442010000000100000001006b78", "type 120"}, {"444442010000000200000001006b7400000001006b74", "repeated"}, {"4444420100000001ffffffff", "negative length"}};
        for (String[] each : wrong) Check.fails(IOException.class, each[1], () -> read(HexFormat.of().parseHex(each[0])));
    }
}
