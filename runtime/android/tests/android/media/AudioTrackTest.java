package android.media;

import ddb.runtime.TestSound;
import ddb.testing.Check;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.Arrays;

final class AudioTrackTest {
    private static final int MUSIC = 3, MODE_STATIC = 0;

    private static AudioTrack track(int channels, int encoding, int size) { return new AudioTrack(MUSIC, 8000, channels, encoding, size, AudioTrack.MODE_STREAM); }

    static void tellsHowLargeABufferMustBe() {
        Check.equal(48000 / 25 * 4, AudioTrack.getMinBufferSize(48000, AudioFormat.CHANNEL_OUT_STEREO, AudioFormat.ENCODING_PCM_16BIT));
        Check.equal(48000 / 25 * 4, AudioTrack.getMinBufferSize(48000, AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_FLOAT));
        for (int[] wrong : new int[][] {{0, 4, 2}, {7999, 4, 2}, {192_001, 4, 2}, {48000, 0x3ff, 2}, {48000, 4, 9}})
            Check.equal(AudioTrack.ERROR_BAD_VALUE, AudioTrack.getMinBufferSize(wrong[0], wrong[1], wrong[2]));
    }

    static void playsInTheOrderOfWriting() throws Exception {
        try (TestSound sound = new TestSound()) {
            AudioTrack track = track(AudioFormat.CHANNEL_OUT_STEREO, AudioFormat.ENCODING_PCM_16BIT, 10);
            Check.equal(AudioTrack.STATE_INITIALIZED, track.getState());
            // Only whole frames fit.
            Check.equal(8, track.write(new byte[] {1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0}, 0, 12));
            Check.equal(0, track.getPlaybackHeadPosition());
            track.play();
            Check.equal(2, track.write(new short[] {0, 5, 6}, 1, 2));
            Check.equal(Arrays.asList("8000 2 [1, 2, 3, 4]", "8000 2 [5, 6]"), sound.heard());
            Check.equal(3, track.getPlaybackHeadPosition());
            track.stop();
            Check.equal(0, track.getPlaybackHeadPosition());
            Check.equal(AudioTrack.PLAYSTATE_STOPPED, track.getPlayState());
        }
    }

    static void convertsSamples() throws Exception {
        try (TestSound sound = new TestSound()) {
            AudioTrack loud = track(AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_FLOAT, 64);
            loud.play();
            Check.equal(4, loud.write(new float[] {0, 0.5f, -1, 2}, 0, 4, AudioTrack.WRITE_BLOCKING));
            AudioTrack bytes = track(AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_8BIT, 64);
            bytes.setVolume(0.5f);
            bytes.play();
            Check.equal(3, bytes.write(new byte[] {(byte) 128, 0, (byte) 192}, 0, 3));
            Check.equal(Arrays.asList("8000 1 [0, 16384, -32768, 32767]", "8000 1 [0, -16384, 8192]"), sound.heard());
        }
    }

    static void takesBuffersAndSplitsLongOnes() throws Exception {
        try (TestSound sound = new TestSound()) {
            AudioTrack track = track(AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT, 64);
            track.play();
            ByteBuffer from = ByteBuffer.allocateDirect(6002).order(ByteOrder.nativeOrder());
            from.position(2);
            Check.equal(6000, track.write(from, 6000, AudioTrack.WRITE_BLOCKING));
            Check.equal(0, from.remaining());
            Check.equal(2, sound.heard().size());
            Check.equal(3000, track.getPlaybackHeadPosition());
            Check.equal(AudioTrack.ERROR_BAD_VALUE, track.write(from, 1, AudioTrack.WRITE_BLOCKING));
        }
    }

    static void doesNotWaitWhenAskedNotTo() throws Exception {
        try (TestSound sound = new TestSound()) {
            AudioTrack track = track(AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT, 64);
            track.play();
            // Each block is a quarter of a second.
            int taken = track.write(new short[8000], 0, 8000, AudioTrack.WRITE_NON_BLOCKING);
            Check.that(taken > 0 && taken < 8000, "part of it is taken, not " + taken);
            Check.equal(1, sound.heard().size());
        }
    }

    static void refusesWhatCannotWork() throws Exception {
        Check.fails(IllegalArgumentException.class, "kind", () -> track(AudioFormat.CHANNEL_OUT_MONO, 9, 64));
        Check.fails(IllegalArgumentException.class, "size", () -> track(AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT, 0));
        try (TestSound sound = new TestSound()) {
            Check.equal(AudioTrack.STATE_UNINITIALIZED, new AudioTrack(MUSIC, 8000, 4, 2, 64, MODE_STATIC).getState());
            AudioTrack track = track(AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT, 64);
            Check.equal(AudioTrack.ERROR_BAD_VALUE, track.write(new byte[4], 2, 3));
            Check.equal(AudioTrack.ERROR_BAD_VALUE, track.write(new float[4], 0, 4, AudioTrack.WRITE_BLOCKING));
            track.release();
            Check.equal(AudioTrack.ERROR_INVALID_OPERATION, track.write(new byte[4], 0, 4));
            Check.equal(AudioTrack.ERROR_INVALID_OPERATION, track.setVolume(1));
            Check.fails(IllegalStateException.class, "not initialized", track::play);
            Check.equal(0, sound.heard().size());
        }
    }

    static void saysWhenThereIsNoSound() throws Exception {
        TestSound sound = new TestSound();
        sound.close();
        Check.equal(AudioTrack.STATE_UNINITIALIZED, track(AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT, 64).getState());
    }

    static void forgetsWhatWasNotPlayed() throws Exception {
        try (TestSound sound = new TestSound()) {
            AudioTrack track = track(AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT, 64);
            track.write(new short[] {1, 2}, 0, 2);
            track.flush();
            track.play();
            track.pause();
            Check.equal(AudioTrack.PLAYSTATE_PAUSED, track.getPlayState());
            Check.equal(1, track.write(new short[] {3}, 0, 1));
            track.play();
            Check.equal(Arrays.asList("8000 1 [3]"), sound.heard());
        }
    }

    static void builds() throws Exception {
        try (TestSound sound = new TestSound()) {
            AudioAttributes game = new AudioAttributes.Builder().setUsage(14).setContentType(4).setFlags(1).setFlags(2).build();
            Check.equal("14 4 3", game.getUsage() + " " + game.getContentType() + " " + new AudioAttributes.Builder(game).build().getFlags());
            AudioFormat format = new AudioFormat.Builder().setSampleRate(44100).setChannelIndexMask(3).build();
            Check.equal(4, new AudioFormat.Builder(format).build().getFrameSizeInBytes());
            AudioTrack track = new AudioTrack.Builder().setAudioAttributes(game).setAudioFormat(format).setTransferMode(AudioTrack.MODE_STREAM).build();
            Check.equal("44100 2 1764", track.getSampleRate() + " " + track.getChannelCount() + " " + track.getBufferSizeInFrames());
            Check.equal(1764, new AudioTrack.Builder().setAudioFormat(format).setBufferSizeInBytes(7056).build().getBufferCapacityInFrames());
            Check.equal(0, sound.heard().size());
        }
    }
}
