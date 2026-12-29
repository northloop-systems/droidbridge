// Whether stdcpp.c works on Android's own libraries.
typedef unsigned long Size;
extern void *_Znwm(Size), *_Znam(Size), *_ZnwmSt11align_val_t(Size, Size), *_ZnwmRKSt9nothrow_t(Size, const void *);
extern void _ZdlPv(void *), _ZdaPv(void *), _ZdlPvmSt11align_val_t(void *, Size, Size);
extern int __cxa_guard_acquire(char *);
extern void __cxa_guard_release(char *), __cxa_guard_abort(char *);
extern int pthread_create(Size *, const void *, void *(*)(void *), void *), pthread_join(Size, void **), usleep(unsigned);
extern const char _ZSt7nothrow;

static char guard[8];
static int made;
static void *make(void *unused) {
    if (__cxa_guard_acquire(guard)) {
        usleep(20000);
        ++made; // Only one thread gets here.
        __cxa_guard_release(guard);
    }
    return made == 1 ? 0 : guard;
}

int ddb_fixture_main(void) {
    char *a = _Znwm(0), *b = _Znam(100), *c = _ZnwmSt11align_val_t(3, 256);
    if (!a || a == b || (Size)c % 256) return 1;
    for (int i = 0; i < 100; ++i) b[i] = 1;
    _ZdlPv(a); _ZdaPv(b); _ZdlPvmSt11align_val_t(c, 3, 256); _ZdlPv(0);
    if (_ZnwmRKSt9nothrow_t(1UL << 62, &_ZSt7nothrow)) return 2;
    // The first attempt fails, so another follows.
    if (__cxa_guard_acquire(guard) != 1) return 3;
    __cxa_guard_abort(guard);
    Size threads[8];
    for (int i = 0; i < 8; ++i) if (pthread_create(&threads[i], 0, make, 0)) return 4;
    for (int i = 0; i < 8; ++i) {
        void *wrong;
        if (pthread_join(threads[i], &wrong) || wrong) return 5;
    }
    return made != 1 || guard[0] != 1 || __cxa_guard_acquire(guard);
}
