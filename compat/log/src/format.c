// Messages with values in them. Rust cannot define functions like these.
#include <stdarg.h>
#include <stddef.h>
extern int vsnprintf(char *, size_t, const char *, va_list);
extern int __android_log_write(int, const char *, const char *);

int __android_log_vprint(int priority, const char *tag, const char *format, va_list args) {
    char message[1024]; // As in Android, the rest of a longer one is lost.
    if (!format || vsnprintf(message, sizeof(message), format, args) < 0) return -1;
    return __android_log_write(priority, tag, message);
}

int __android_log_print(int priority, const char *tag, const char *format, ...) {
    va_list args;
    va_start(args, format);
    int result = __android_log_vprint(priority, tag, format, args);
    va_end(args);
    return result;
}
