package ddb.assets;

import java.io.IOException;

/**
 * Host-owned access to one verified application's package asset namespace.
 * This interface does not resolve host paths, URLs, Android ContentProviders,
 * file descriptors or mappings. Each successful open owns a distinct handle.
 * The caller serializes backend operations for one AssetManager lifetime.
 */
public interface AssetBackend extends AutoCloseable {
    int MAX_READ_BYTES = 128 * 1024;

    /**
     * Open a normalized, exact, relative file name in the asset namespace.
     * Missing files (including directories) throw FileNotFoundException.
     */
    AssetFile open(String relativePath) throws IOException;

    /**
     * Return exact immediate child names, files and directories, without slash
     * or path prefixes. Empty string is the root; an existing empty directory
     * returns an empty array. A missing directory or a file throws
     * FileNotFoundException. No null, duplicate or malformed child names.
     */
    String[] list(String relativeDirectory) throws IOException;

    /** Idempotent release of this backend and its broker/session resources. */
    @Override void close() throws IOException;

    interface AssetFile extends AutoCloseable {
        /** Immutable logical byte length of this open verified asset. */
        long length() throws IOException;

        /**
         * Read at the given logical offset into only the requested destination
         * slice. No hidden cursor, pathname re-resolution or whole-file copy.
         * Length must be at most MAX_READ_BYTES. A positive short read is legal.
         * For a zero-length request return zero; for a nonempty request at EOF
         * return -1. Before EOF return 1..len, neither zero nor -1, and never
         * extend past the immutable length. I/O or integrity errors throw.
         */
        int readAt(long offset, byte[] destination, int off, int len) throws IOException;

        /** Idempotent release of this distinct file handle. */
        @Override void close() throws IOException;
    }
}
