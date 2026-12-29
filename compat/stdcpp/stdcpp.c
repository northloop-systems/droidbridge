// Android's `libstdc++.so`: only the functions that the C++ compiler itself calls.
// Apps bring the rest of C++ along. The names are those of C++, for a 64-bit computer.
typedef unsigned long Size;
extern void *malloc(Size), free(void *), abort(void) __attribute__((noreturn));
extern int posix_memalign(void **, Size, Size), sched_yield(void);

const char _ZSt7nothrow = 0;

void *_ZnwmRKSt9nothrow_t(Size size, const void *mark) { return malloc(size ? size : 1); }
void *_ZnamRKSt9nothrow_t(Size size, const void *mark) { return _ZnwmRKSt9nothrow_t(size, mark); }
void *_ZnwmSt11align_val_tRKSt9nothrow_t(Size size, Size align, const void *mark) {
    void *found;
    return posix_memalign(&found, align < sizeof(void *) ? sizeof(void *) : align, size ? size : 1) ? 0 : found;
}
void *_ZnamSt11align_val_tRKSt9nothrow_t(Size size, Size align, const void *mark) { return _ZnwmSt11align_val_tRKSt9nothrow_t(size, align, mark); }

// Without exceptions, running out of memory can only end the app.
static void *there(void *found) { if (!found) abort(); return found; }
void *_Znwm(Size size) { return there(_ZnwmRKSt9nothrow_t(size, 0)); }
void *_Znam(Size size) { return _Znwm(size); }
void *_ZnwmSt11align_val_t(Size size, Size align) { return there(_ZnwmSt11align_val_tRKSt9nothrow_t(size, align, 0)); }
void *_ZnamSt11align_val_t(Size size, Size align) { return _ZnwmSt11align_val_t(size, align); }

// The size, the alignment and the mark of `delete` are not needed.
#define DELETE(name) void name(void *block) { free(block); }
DELETE(_ZdlPv) DELETE(_ZdaPv) DELETE(_ZdlPvm) DELETE(_ZdaPvm)
DELETE(_ZdlPvRKSt9nothrow_t) DELETE(_ZdaPvRKSt9nothrow_t)
DELETE(_ZdlPvSt11align_val_t) DELETE(_ZdaPvSt11align_val_t)
DELETE(_ZdlPvmSt11align_val_t) DELETE(_ZdaPvmSt11align_val_t)
DELETE(_ZdlPvSt11align_val_tRKSt9nothrow_t) DELETE(_ZdaPvSt11align_val_tRKSt9nothrow_t)

void __cxa_pure_virtual(void) { abort(); }

// A `static` in a function is made once, by the first thread. The compiler reads the
// first byte: 1 when it is ready. The next says that a thread is making it.
int __cxa_guard_acquire(char *guard) {
    for (;;) {
        if (__atomic_load_n(guard, __ATOMIC_ACQUIRE)) return 0;
        if (!__atomic_exchange_n(guard + 1, 1, __ATOMIC_ACQUIRE)) {
            // Another may have finished in between.
            if (!__atomic_load_n(guard, __ATOMIC_ACQUIRE)) return 1;
            __atomic_store_n(guard + 1, 0, __ATOMIC_RELEASE);
            return 0;
        }
        sched_yield();
    }
}
void __cxa_guard_release(char *guard) {
    __atomic_store_n(guard, 1, __ATOMIC_RELEASE);
    __atomic_store_n(guard + 1, 0, __ATOMIC_RELEASE);
}
void __cxa_guard_abort(char *guard) { __atomic_store_n(guard + 1, 0, __ATOMIC_RELEASE); }
