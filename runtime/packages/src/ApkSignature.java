import com.android.apksig.ApkVerifier;
import com.android.apksig.apk.ApkFormatException;
import com.android.apksig.util.DataSink;
import com.android.apksig.util.DataSource;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.security.cert.CertificateEncodingException;
import java.util.Objects;

/** Checks who signed an APK of the bundle, with Android's own code for that. */
final class ApkSignature {
    /** Android 7, from which on there is version 2 of the signature. */
    private static final int FIRST_SDK = 24;

    private ApkSignature() { }

    /** Throws unless the APK is unchanged, and this certificate alone signed it in versions 2 and 3. */
    static void check(ApkReader apk, byte[] certificate) throws IOException {
        DataSource source = new Part(apk, 0, apk.size);
        // By its own manifest, version 3 alone may be enough for an APK.
        check(new ApkVerifier.Builder(source), certificate);
        ApkVerifier.Result both = check(new ApkVerifier.Builder(source).setMinCheckedPlatformVersion(FIRST_SDK), certificate);
        if (!both.isVerifiedUsingV2Scheme() || !both.isVerifiedUsingV3Scheme())
            throw new IOException("the APK must be signed in versions 2 and 3");
    }

    private static ApkVerifier.Result check(ApkVerifier.Builder verifier, byte[] certificate) throws IOException {
        try {
            ApkVerifier.Result result = verifier.build().verify();
            var signers = result.getSignerCertificates();
            if (!result.isVerified() || signers.size() != 1) throw new IOException("the APK's signature is not valid");
            byte[] found = MessageDigest.getInstance("SHA-256").digest(signers.get(0).getEncoded());
            if (!MessageDigest.isEqual(found, certificate)) throw new IOException("the APK is signed by someone else");
            return result;
        } catch (ApkFormatException | CertificateEncodingException | NoSuchAlgorithmException damaged) {
            throw new IOException("the APK's signature cannot be checked", damaged);
        }
    }

    /** A part of the APK, read when it is needed. */
    record Part(ApkReader apk, long start, long size) implements DataSource {
        private static final int MAX_BUFFER = 16 * 1024 * 1024;

        @Override public DataSource slice(long offset, long length) {
            Objects.checkFromIndexSize(offset, length, size);
            return new Part(apk, start + offset, length);
        }
        @Override public ByteBuffer getByteBuffer(long offset, int length) throws IOException {
            if (length > MAX_BUFFER) throw new IOException("the APK's signature is too large");
            ByteBuffer buffer = ByteBuffer.allocate(length);
            copyTo(offset, length, buffer);
            return buffer.flip();
        }
        @Override public void copyTo(long offset, int length, ByteBuffer to) throws IOException {
            feed(offset, length, new DataSink() {
                @Override public void consume(byte[] data, int from, int count) { to.put(data, from, count); }
                @Override public void consume(ByteBuffer data) { to.put(data); }
            });
        }
        @Override public void feed(long offset, long length, DataSink to) throws IOException {
            Objects.checkFromIndexSize(offset, length, size);
            byte[] buffer = new byte[(int) Math.min(ApkReader.CHUNK, length)];
            for (long done = 0; done < length;) {
                int count = (int) Math.min(buffer.length, length - done);
                apk.read(start + offset + done, buffer, count);
                to.consume(buffer, 0, count);
                done += count;
            }
        }
    }
}
