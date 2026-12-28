import com.android.apksig.ApkSigner;
import com.android.apksig.ApkVerifier;
import com.android.apksig.KeyConfig;
import java.io.File;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.KeyStore;
import java.security.MessageDigest;
import java.security.PrivateKey;
import java.security.cert.X509Certificate;
import java.util.HexFormat;
import java.util.List;

/**
 * signer APK: prints who signed it, as the SHA-256 of the certificate, or
 * "changed", "old" or "several" if that signature is not good enough.
 * sign KEYSTORE PASSWORD ALIAS APK...: signs these files again, in place.
 */
public final class ApkSign {
    private static String signer(File apk) throws Exception {
        var result = new ApkVerifier.Builder(apk).setMinCheckedPlatformVersion(24).build().verify();
        if (!result.isVerified()) return "changed";
        if (!result.isVerifiedUsingV2Scheme() && !result.isVerifiedUsingV3Scheme()) return "old";
        var certificates = result.getSignerCertificates();
        if (certificates.size() != 1) return "several";
        return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(certificates.get(0).getEncoded()));
    }

    private static void sign(Path store, char[] password, String alias, List<String> apks) throws Exception {
        KeyStore keys = KeyStore.getInstance("PKCS12");
        try (InputStream in = Files.newInputStream(store)) { keys.load(in, password); }
        // Android's app bundles always use this name for the old signature.
        var signer = new ApkSigner.SignerConfig.Builder("BNDLTOOL", new KeyConfig.Jca((PrivateKey) keys.getKey(alias, password)),
                List.of((X509Certificate) keys.getCertificate(alias))).build();
        for (String apk : apks) {
            Path to = Path.of(apk), partial = Path.of(apk + ".signed");
            // Splits often do not say which Android they need, so they need the old signature too.
            new ApkSigner.Builder(List.of(signer)).setInputApk(to.toFile()).setOutputApk(partial.toFile()).setMinSdkVersion(1)
                    .setV1SigningEnabled(true).setV2SigningEnabled(true).setV3SigningEnabled(true).setV4SigningEnabled(false).build().sign();
            Files.move(partial, to, StandardCopyOption.REPLACE_EXISTING);
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length == 2 && args[0].equals("signer")) System.out.println(signer(new File(args[1])));
        else if (args.length > 4 && args[0].equals("sign")) sign(Path.of(args[1]), args[2].toCharArray(), args[3], List.of(args).subList(4, args.length));
        else throw new IllegalArgumentException("usage: signer APK | sign KEYSTORE PASSWORD ALIAS APK...");
    }

    private ApkSign() { }
}
