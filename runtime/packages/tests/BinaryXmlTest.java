import ddb.testing.Check;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.Arrays;
import java.util.List;
import java.util.Random;

final class BinaryXmlTest {
    private static BinaryXmlWriter.Tag sample(String text) {
        return new BinaryXmlWriter.Tag("root").plain("name", text).number("size", 0x01010001, -5).flag("on", 0x01010002, true).flag("off", 0x01010003, false)
                .put(BinaryXmlWriter.ANDROID, "hex", 0x01010004, BinaryXml.TYPE_HEXADECIMAL, 16)
                .with(new BinaryXmlWriter.Tag("first").with(new BinaryXmlWriter.Tag(BinaryXmlWriter.BUNDLE, "deep")), new BinaryXmlWriter.Tag("second"));
    }
    private static BinaryXml.Attribute find(BinaryXml.Element element, String namespace, String name) { return element.attribute(new BinaryXml.Name(namespace, name)); }

    static void readsBothKindsOfText() throws Exception {
        for (String text : new String[] {"", "text", "\u00e9\u4e16\uD83D\uDE00", "x".repeat(127), "\u00e9".repeat(100), "x".repeat(128), "x".repeat(5000)}) {
            for (boolean utf8 : new boolean[] {true, false}) {
                BinaryXml.Element root = BinaryXml.parse(BinaryXmlWriter.write(sample(text), utf8));
                Check.equal(new BinaryXml.Name("", "root"), root.name());
                Check.equal(text, find(root, "", "name").text());
                Check.equal(-5, find(root, BinaryXmlWriter.ANDROID, "size").number());
                Check.equal(16, find(root, BinaryXmlWriter.ANDROID, "hex").number());
                Check.equal(0x01010001, find(root, BinaryXmlWriter.ANDROID, "size").resource);
                Check.that(find(root, BinaryXmlWriter.ANDROID, "on").flag() && !find(root, BinaryXmlWriter.ANDROID, "off").flag(), "flags");
                Check.equal(null, find(root, "", "size"));
                Check.equal(List.of("first", "second"), root.children().stream().map(child -> child.name().local()).toList());
                Check.equal(new BinaryXml.Name(BinaryXmlWriter.BUNDLE, "deep"), root.children().get(0).children().get(0).name());
            }
        }
    }

    static void valuesHaveTypes() throws Exception {
        BinaryXml.Element root = BinaryXml.parse(BinaryXmlWriter.write(sample("a")));
        BinaryXml.Attribute text = find(root, "", "name"), number = find(root, BinaryXmlWriter.ANDROID, "size");
        for (Check.Action wrong : List.<Check.Action>of(text::number, text::flag, number::text, number::flag)) Check.fails(IOException.class, "damaged", wrong);
    }

    private static void refuses(byte[] bytes) { Check.fails(IOException.class, "manifest", () -> BinaryXml.parse(bytes)); }

    static void refusesWhatIsCutOff() {
        byte[] good = BinaryXmlWriter.write(sample("text"), true);
        for (int length = 0; length < good.length; length++) {
            byte[] part = Arrays.copyOf(good, length);
            refuses(part);
            // And also if it says that it is that long.
            if (length < 8) continue;
            ByteBuffer.wrap(part).order(ByteOrder.LITTLE_ENDIAN).putInt(4, length);
            refuses(part);
        }
    }

    /** Whatever is in it, it is read or refused, and nothing else happens. */
    static void damageIsNoSurprise() {
        Random random = new Random(1);
        for (boolean utf8 : new boolean[] {true, false}) {
            byte[] good = BinaryXmlWriter.write(sample("text"), utf8);
            for (int i = 0; i < 20_000; i++) {
                byte[] bad = good.clone();
                for (int times = random.nextInt(3); times >= 0; times--) bad[random.nextInt(bad.length)] = (byte) (random.nextBoolean() ? random.nextInt() : random.nextInt(4) - 1);
                try {
                    BinaryXml.Element root = BinaryXml.parse(bad);
                    for (BinaryXml.Attribute attribute : root.attributes()) if (attribute.type == BinaryXml.TYPE_STRING) attribute.text();
                } catch (IOException refused) {
                    // As it should be.
                }
            }
        }
    }

    static void refusesWhatHasNoSense() {
        byte[] whole = BinaryXmlWriter.write(new BinaryXmlWriter.Tag("a"));
        int poolSize = ByteBuffer.wrap(whole).order(ByteOrder.LITTLE_ENDIAN).getInt(12);
        byte[] pool = Arrays.copyOfRange(whole, 8, 8 + poolSize);
        // The strings are "android", its address and "a".
        byte[] open = BinaryXmlWriter.part(0x100, 16, BinaryXmlWriter.ints(1, -1, 0, 1)), close = BinaryXmlWriter.part(0x101, 16, BinaryXmlWriter.ints(1, -1, 0, 1));
        byte[] start = BinaryXmlWriter.part(0x102, 16, BinaryXmlWriter.ints(1, -1, -1, 2, 20 | 20 << 16, 0, 0)), end = BinaryXmlWriter.part(0x103, 16, BinaryXmlWriter.ints(1, -1, -1, 2));
        byte[] map = BinaryXmlWriter.part(0x180, 8, BinaryXmlWriter.ints(1)), largeMap = BinaryXmlWriter.part(0x180, 8, BinaryXmlWriter.ints(1, 2, 3, 4));
        byte[] text = BinaryXmlWriter.part(0x104, 16, BinaryXmlWriter.ints(1, -1, 0, 0, 0));
        byte[] twice = BinaryXmlWriter.part(0x102, 16, BinaryXmlWriter.join(BinaryXmlWriter.ints(1, -1, -1, 2, 20 | 20 << 16, 2, 0),
                BinaryXmlWriter.ints(-1, 2, -1, 8 | 0x10 << 24, 1), BinaryXmlWriter.ints(-1, 2, -1, 8 | 0x10 << 24, 1)));
        Check.that(works(pool, open, start, end, close) && works(pool, map, start, end), "the parts are right");
        byte[][][] wrong = {{pool}, {start, end}, {pool, pool, start, end}, {pool, start}, {pool, end}, {pool, start, end, start, end}, {pool, open, start, end},
                {pool, close, start, end}, {pool, start, end, map}, {pool, map, map, start, end}, {pool, largeMap, start, end}, {pool, start, text, end}, {pool, twice, end}};
        for (byte[][] parts : wrong) refuses(BinaryXmlWriter.part(3, 8, BinaryXmlWriter.join(parts)));
        byte[][] deep = new byte[131][], many = new byte[34][];
        Arrays.fill(deep, 1, 66, start);
        Arrays.fill(deep, 66, 131, end);
        Arrays.fill(many, open);
        deep[0] = many[0] = pool;
        refuses(BinaryXmlWriter.part(3, 8, BinaryXmlWriter.join(deep)));
        refuses(BinaryXmlWriter.part(3, 8, BinaryXmlWriter.join(many)));
        refuses(new byte[1024 * 1024 + 1]);
    }
    private static boolean works(byte[]... parts) {
        try {
            return BinaryXml.parse(BinaryXmlWriter.part(3, 8, BinaryXmlWriter.join(parts))).name().local().equals("a");
        } catch (IOException failure) {
            throw new AssertionError(failure);
        }
    }
}
