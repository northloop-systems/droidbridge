import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.nio.file.attribute.PosixFilePermission;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.Set;
import java.util.regex.Pattern;

/** Checks the APKs of an app one after the other, the base first, and then if they belong together. */
final class Admission {
    static final Set<PosixFilePermission> READ_ONLY = PosixFilePermissions.fromString("r--------");
    static final Set<PosixFilePermission> OWN_FILE = PosixFilePermissions.fromString("rw-------");
    static final Set<PosixFilePermission> OWN_FOLDER = PosixFilePermissions.fromString("rwx------");
    /** For each APK that has more than assets, and for all of them. */
    static final long MAX_APK = 256L * 1024 * 1024;
    private static final long MAX_APKS = 512L * 1024 * 1024;
    /** For all APKs that have only assets, compressed or not. */
    static final long MAX_ASSETS = 1_300_000_000L;
    private static final Pattern MEMBER = Pattern.compile("[A-Za-z0-9_.-]{1,128}\\.apk");
    private static final Pattern SIGNER = Pattern.compile("[0-9a-f]{64}");

    private final byte[] signer;
    private final List<InstallIdentity> identities = new ArrayList<>();
    private long total;
    private long assets;
    private long expandedAssets;

    /** The signer is the SHA-256 of its certificate, in hexadecimal digits. */
    Admission(String signer) throws IOException {
        if (!SIGNER.matcher(signer).matches()) throw new IOException("invalid signer");
        this.signer = HexFormat.of().parseHex(signer);
    }

    /** The bundle must be the launcher's own, so that nobody else can change it after it was checked. */
    static void checkBundle(Path bundle, List<String> members) throws IOException {
        if (!Files.isRegularFile(bundle, LinkOption.NOFOLLOW_LINKS) || !Files.getPosixFilePermissions(bundle).equals(READ_ONLY)
                || !Files.getPosixFilePermissions(bundle.toAbsolutePath().getParent()).equals(OWN_FOLDER))
            throw new IOException("the bundle must be a file that cannot be changed, in a private folder");
        if (members.isEmpty() || members.size() > InstallIdentity.MAX_APKS || Set.copyOf(members).size() != members.size()
                || !members.stream().allMatch(member -> MEMBER.matcher(member).matches()))
            throw new IOException("no, too many, repeated or invalid APKs");
    }

    /**
     * Checks one APK, after which only its assets can be read. The result is if it has nothing else.
     * If it has, and there is a file to copy it to, then that is what was checked.
     */
    boolean admit(ApkReader apk, Path copy) throws IOException {
        boolean base = identities.isEmpty();
        if (apk.size > (base ? MAX_APK : MAX_ASSETS)) throw new IOException("the APK is too large");
        ApkSignature.check(apk, signer);
        long expanded = base ? 0 : apk.assetOnlySize();
        if (expanded > 0) {
            assets += apk.size;
            expandedAssets += expanded;
            if (assets > MAX_ASSETS || expandedAssets > MAX_ASSETS) throw new IOException("the app's assets are too large");
        } else {
            total += apk.size;
            if (apk.size > MAX_APK || total > MAX_APKS) throw new IOException("the app's APKs are too large");
            if (copy != null) copy(apk, copy);
        }
        InstallIdentity identity = apk.identity();
        boolean expected = expanded > 0 ? identity.isForAssets() : base ? identity.split().isEmpty()
                : !identity.split().isEmpty() && !identity.feature() && identity.configOf().isEmpty() && identity.uses().isEmpty();
        if (!expected) throw new IOException("DroidBridge does not support this kind of split APK");
        identities.add(identity);
        return expanded > 0;
    }

    InstallIdentity last() { return identities.get(identities.size() - 1); }
    void finish(String packageName) throws IOException { InstallIdentity.verify(identities, packageName); }

    private static void copy(ApkReader apk, Path to) throws IOException {
        byte[] buffer = new byte[ApkReader.CHUNK];
        try (OutputStream out = Files.newOutputStream(to, StandardOpenOption.WRITE)) {
            for (long at = 0; at < apk.size;) {
                int count = (int) Math.min(buffer.length, apk.size - at);
                apk.read(at, buffer, count);
                out.write(buffer, 0, count);
                at += count;
            }
        }
    }
}
