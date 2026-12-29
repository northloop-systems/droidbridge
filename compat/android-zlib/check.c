// Independent LP64 z_stream layout, without host headers or a host libz.
typedef struct {
    const unsigned char *next_in;
    unsigned avail_in;
    unsigned long total_in;
    unsigned char *next_out;
    unsigned avail_out;
    unsigned long total_out;
    void *msg, *state, *zalloc, *zfree, *opaque;
    int data_type;
    unsigned long adler, reserved;
} Stream;
extern const char *zlibVersion(void);
extern int inflateInit_(Stream *, const char *, int);
extern int inflateInit2_(Stream *, int, const char *, int);
extern int inflate(Stream *, int);
extern int inflateEnd(Stream *);
extern int compress(unsigned char *, unsigned long *, const unsigned char *, unsigned long);
extern int uncompress(unsigned char *, unsigned long *, const unsigned char *, unsigned long);
extern unsigned long crc32(unsigned long, const unsigned char *, unsigned);

int ddb_fixture_main(void) {
    const unsigned char input[] = {120,156,115,41,202,207,76,113,42,202,76,73,79,5,0,25,31,4,64};
    const char expected[] = "DroidBridge";
    unsigned char output[12];
    Stream s = {0};
    if (inflateInit_(&s, zlibVersion(), sizeof(s) - 1) != -6) return 1;
    for (int raw = 0; raw <= 1; ++raw) {
        int rc = raw ? inflateInit2_(&s, -15, "1.2.13", sizeof(s))
                     : inflateInit_(&s, zlibVersion(), sizeof(s));
        if (rc) return 2;
        s.next_in = input + 2 * raw;
        s.avail_in = sizeof(input) - 6 * raw;
        s.next_out = output;
        s.avail_out = 4;
        if (inflate(&s, 0) != 0 || s.total_out != 4) return 3;
        s.avail_out = sizeof(output) - 4;
        if (inflate(&s, 4) != 1 || s.total_out != sizeof(expected) - 1 || s.avail_in) return 4;
        for (unsigned i = 0; i < s.total_out; ++i)
            if (output[i] != expected[i]) return 5;
        if (inflateEnd(&s) != 0) return 6;
    }
    unsigned char packed[64], back[64];
    unsigned long size = sizeof packed, length = sizeof back;
    if (compress(packed, &size, output, 11) || uncompress(back, &length, packed, size) || length != 11) return 7;
    for (unsigned i = 0; i < length; ++i)
        if (back[i] != expected[i]) return 8;
    if (crc32(0, (const unsigned char *)"123456789", 9) != 0xcbf43926) return 9;
    return 0;
}
