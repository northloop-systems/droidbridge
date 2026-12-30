// Checks that QEMU notices when a program replaces code that has already run, as
// apps with a compiler of their own and patches do. faster.patch finds the target
// of a jump in a table, which must forget the old code, for every thread.
typedef unsigned long size;
typedef int (*code)(void);
void *mmap(void *, size, int, int, int, long);
int munmap(void *, size);
int pthread_create(long *, const void *, void *(*)(void *), void *);
int pthread_join(long, void **);
int puts(const char *);

enum { PAGE = 4096, ALL = 7, PRIVATE = 2, FIXED = 16, ANONYMOUS = 32, THREADS = 3, ROUNDS = 2000 };

static unsigned *page;
static int turn, done, wrong;

// A function that returns this number.
static void write(unsigned *at, int number) {
    at[0] = 0x52800000u | (unsigned)(number & 0xffff) << 5; // mov w0, number
    at[1] = 0xd65f03c0u;                                    // ret
    for (int i = 0; i < 2; i++) __asm__ volatile("dc cvau, %0; dsb ish; ic ivau, %0; dsb ish; isb" :: "r"(at + i));
}
static int run(unsigned *at) {
    __asm__ volatile("isb");
    code volatile function = (code)at;
    return function();
}

// Runs each new function, together with the other threads.
static void *follow(void *unused) {
    (void)unused;
    for (int seen = 0; seen < ROUNDS; ) {
        int now = __atomic_load_n(&turn, __ATOMIC_ACQUIRE);
        if (now == seen) { __asm__ volatile("yield"); continue; }
        for (int i = 0; i < 20; i++) if (run(page) != now) __atomic_store_n(&wrong, now, __ATOMIC_RELAXED);
        seen = now;
        __atomic_add_fetch(&done, 1, __ATOMIC_RELEASE);
    }
    return 0;
}

int ddb_fixture_main(void) {
    page = mmap(0, PAGE, ALL, PRIVATE | ANONYMOUS, -1, 0);
    if (page == (void *)-1L) return 2;
    // Many functions at once, further apart than one instruction. Twice, for the table.
    for (int pass = 0; pass < 2; pass++) for (int i = 0; i < 256; i++) write(page + 4 * i, i + 1000 * pass);
    for (int pass = 0; pass < 3; pass++) for (int i = 0; i < 256; i++) if (run(page + 4 * i) != i + 1000) return 3;
    // Other code in the same place, first written over, then as a new mapping.
    for (int i = 1; i < ROUNDS; i++) { write(page, i); if (run(page) != i || run(page) != i) return 4; }
    for (int i = 1; i < 200; i++) {
        if (munmap(page, PAGE) || mmap(page, PAGE, ALL, PRIVATE | ANONYMOUS | FIXED, -1, 0) != page) return 5;
        write(page, i);
        if (run(page) != i) return 6;
    }
    long threads[THREADS];
    for (int i = 0; i < THREADS; i++) if (pthread_create(&threads[i], 0, follow, 0)) return 7;
    for (int i = 1; i <= ROUNDS; i++) {
        write(page, i);
        __atomic_store_n(&done, 0, __ATOMIC_RELAXED);
        __atomic_store_n(&turn, i, __ATOMIC_RELEASE);
        while (__atomic_load_n(&done, __ATOMIC_ACQUIRE) < THREADS) __asm__ volatile("yield");
    }
    for (int i = 0; i < THREADS; i++) pthread_join(threads[i], 0);
    if (wrong) return 8;
    puts("QEMU runs changed code");
    return 0;
}
