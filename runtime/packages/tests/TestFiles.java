import com.android.apksig.ApkSigner;
import com.android.apksig.KeyConfig;
import ddb.testing.Check;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.security.KeyStore;
import java.security.MessageDigest;
import java.security.PrivateKey;
import java.security.cert.X509Certificate;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.zip.Deflater;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

/** Makes the small APKs, libraries and bundles that the tests work with, which are signed for real. */
final class TestFiles {
    static final Path READER = Path.of(System.getProperty("ddb.reader"));
    static final String PACKAGE = "test.app";
    static final char[] PASSWORD = "only-for-tests".toCharArray();
    private static final Path DATA = Path.of(System.getProperty("ddb.testData"));

    private TestFiles() { }

    static Path folder() throws IOException {
        return Files.createTempDirectory(DATA, "test", PosixFilePermissions.asFileAttribute(Admission.OWN_FOLDER)).toRealPath();
    }

    /** A key store with one key called "key", which is made once for all tests. Old versions of Android only know RSA. */
    static Path keys(String name) throws Exception {
        Path file = DATA.resolve(name + ".p12");
        if (Files.exists(file)) return file;
        Process keytool = new ProcessBuilder(Path.of(System.getProperty("java.home"), "bin/keytool").toString(), "-genkeypair", "-storetype", "PKCS12",
                "-keystore", file.toString(), "-storepass", new String(PASSWORD), "-alias", "key", "-keyalg", name.equals("rsa") ? "RSA" : "EC", "-keysize", name.equals("rsa") ? "2048" : "256",
                "-dname", "CN=" + name, "-validity", "9999").redirectErrorStream(true).start();
        String output = new String(keytool.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
        Check.that(keytool.waitFor() == 0, "keytool worked: " + output);
        return file;
    }
    private static KeyStore open(String name) throws Exception {
        KeyStore keys = KeyStore.getInstance("PKCS12");
        try (InputStream in = Files.newInputStream(keys(name))) { keys.load(in, PASSWORD); }
        return keys;
    }
    /** Who signs with it, as the launcher says it. */
    static String signer(String name) throws Exception {
        return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(open(name).getCertificate("key").getEncoded()));
    }

    static byte[] zip(Map<String, byte[]> files, int level) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ZipOutputStream out = new ZipOutputStream(bytes)) {
            out.setLevel(level);
            for (var file : files.entrySet()) {
                out.putNextEntry(new ZipEntry(file.getKey()));
                out.write(file.getValue());
                out.closeEntry();
            }
        }
        return bytes.toByteArray();
    }

    /** One APK of the app, of which more can be said before it is made. */
    static final class Apk {
        final BinaryXmlWriter.Tag manifest = new BinaryXmlWriter.Tag("manifest");
        final Map<String, byte[]> files = new LinkedHashMap<>();
        final List<String> signers = new ArrayList<>(List.of("one"));
        boolean version1, version2 = true, version3 = true;
        BinaryXmlWriter.Tag application = new BinaryXmlWriter.Tag("application").flag("hasCode", 0x0101000c, false);

        Apk(String packageName, String split) {
            manifest.plain("package", packageName).number("versionCode", 0x0101021b, 7);
            if (split != null) manifest.plain("split", split);
            manifest.with(new BinaryXmlWriter.Tag("uses-sdk").number("minSdkVersion", 0x0101020c, 24));
        }
        Apk file(String name, byte[] data) {
            files.put(name, data);
            return this;
        }
        Apk file(String name, String text) { return file(name, text.getBytes(StandardCharsets.UTF_8)); }

        byte[] unsigned() throws IOException {
            Map<String, byte[]> all = new LinkedHashMap<>();
            manifest.children.add(application);
            all.put("AndroidManifest.xml", BinaryXmlWriter.write(manifest));
            manifest.children.remove(application);
            all.putAll(files);
            return zip(all, Deflater.BEST_SPEED);
        }
        byte[] make() throws Exception {
            Path folder = folder(), in = folder.resolve("in"), out = folder.resolve("out");
            Files.write(in, unsigned());
            List<ApkSigner.SignerConfig> configs = new ArrayList<>();
            for (String name : signers) {
                KeyStore keys = open(name);
                configs.add(new ApkSigner.SignerConfig.Builder("KEY", new KeyConfig.Jca((PrivateKey) keys.getKey("key", PASSWORD)),
                        List.of((X509Certificate) keys.getCertificate("key"))).build());
            }
            new ApkSigner.Builder(configs).setInputApk(in.toFile()).setOutputApk(out.toFile()).setMinSdkVersion(24).setV1SigningEnabled(version1)
                    .setV2SigningEnabled(version2).setV3SigningEnabled(version3).setV4SigningEnabled(false).build().sign();
            byte[] apk = Files.readAllBytes(out);
            Files.delete(in);
            Files.delete(out);
            return apk;
        }
    }
    static Apk base() throws IOException { return new Apk(PACKAGE, null).file("lib/arm64-v8a/libgame.so", library(List.of("liblog.so", "libc.so"), "libgame.so", null)); }
    static Apk split(String name) { return new Apk(PACKAGE, name); }

    /** Puts APKs together as the launcher does. */
    static Path bundle(Map<String, byte[]> apks) throws IOException { return bundle(apks, Deflater.BEST_SPEED); }
    static Path bundle(Map<String, byte[]> apks, int level) throws IOException {
        Path file = folder().resolve("app.apkm");
        Files.write(file, zip(apks, level));
        Files.setPosixFilePermissions(file, Admission.READ_ONLY);
        return file;
    }

    /** An ARM64 library that says this about itself, and has nothing else. */
    static byte[] library(List<String> needed, String name, String searchPath) {
        ByteArrayOutputStream texts = new ByteArrayOutputStream();
        texts.write(0);
        List<long[]> entries = new ArrayList<>();
        for (String one : needed) entries.add(new long[] {1, add(texts, one)});
        if (name != null) entries.add(new long[] {14, add(texts, name)});
        if (searchPath != null) entries.add(new long[] {29, add(texts, searchPath)});
        return library(entries, texts.toByteArray());
    }
    private static long add(ByteArrayOutputStream texts, String text) {
        long at = texts.size();
        texts.writeBytes(text.getBytes(StandardCharsets.UTF_8));
        texts.write(0);
        return at;
    }
    static final int LIBRARY_TEXTS = 64 + 2 * 56;
    static byte[] library(List<long[]> entries, byte[] texts) {
        int dynamic = LIBRARY_TEXTS + (texts.length + 7 & ~7), size = 16 * (entries.size() + 3), length = dynamic + size;
        ByteBuffer out = BinaryXmlWriter.little(length);
        out.put(new byte[] {0x7f, 'E', 'L', 'F', 2, 1, 1}).position(16);
        out.putShort((short) 3).putShort((short) 183).putInt(1).putLong(0).putLong(64).putLong(0).putInt(0)
                .putShort((short) 64).putShort((short) 56).putShort((short) 2).putShort((short) 64).putShort((short) 0).putShort((short) 0);
        out.putInt(1).putInt(4).putLong(0).putLong(0x10000).putLong(0).putLong(length).putLong(length).putLong(4096);
        out.putInt(2).putInt(4).putLong(dynamic).putLong(0x10000 + dynamic).putLong(0).putLong(size).putLong(size).putLong(8);
        out.put(texts).position(dynamic);
        for (long[] entry : entries) out.putLong(entry[0]).putLong(entry[1]);
        out.putLong(5).putLong(0x10000 + LIBRARY_TEXTS).putLong(10).putLong(texts.length).putLong(0).putLong(0);
        return out.array();
    }

    /** A program that answers like this in place of the APK reader, and then takes all requests. */
    static Path fakeReader(byte[] answers) throws IOException {
        Path folder = folder(), program = folder.resolve("reader"), data = folder.resolve("answers");
        Files.write(data, answers);
        try (OutputStream out = Files.newOutputStream(program)) { out.write(("#!/bin/bash\ncat '" + data + "'; exec >&-; cat > /dev/null\n").getBytes(StandardCharsets.UTF_8)); }
        Files.setPosixFilePermissions(program, Admission.OWN_FOLDER);
        return program;
    }
}
