package android.util;

import ddb.testing.Check;
import java.util.Random;

final class Base64Test {
    static void linesEndAsInAndroid() {
        Check.equal("YQ==\n", Base64.encodeToString(new byte[] {'a'}, Base64.DEFAULT));
        Check.equal("YQ\r\n", Base64.encodeToString(new byte[] {'a'}, Base64.NO_PADDING | Base64.CRLF));
        Check.equal("", Base64.encodeToString(new byte[0], Base64.DEFAULT));
        Check.equal("A".repeat(76) + "\nAAAA\n", Base64.encodeToString(new byte[60], Base64.DEFAULT));
        Check.equal("--__", Base64.encodeToString(new byte[] {(byte) 0xfb, (byte) 0xef, (byte) 0xff}, Base64.URL_SAFE | Base64.NO_WRAP));
        Check.equal("Yg==", Base64.encodeToString(new byte[] {'a', 'b', 'c'}, 1, 1, Base64.NO_WRAP));
    }
    static void everythingComesBack() {
        Random random = new Random(1);
        for (int length = 0; length < 200; length++) {
            byte[] data = new byte[length];
            random.nextBytes(data);
            for (int flags = 0; flags < 16; flags++) Check.equal(data, Base64.decode(Base64.encode(data, flags), flags));
        }
    }
    static void theEndHasToBeRight() {
        Check.equal(new byte[] {'a', 'b'}, Base64.decode("Y W\nI", 0));
        for (String wrong : new String[] {"Y", "YQ=", "YQ===", "YQ==YQ", "YWJj="}) Check.fails(IllegalArgumentException.class, "bad base-64", () -> Base64.decode(wrong, 0));
    }
}
