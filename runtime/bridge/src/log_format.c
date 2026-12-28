// Format inside the ARM64 process using Bionic's va_list and vsnprintf.
#include <stdarg.h>
#include <stddef.h>
extern int vsnprintf(char *, size_t, const char *, va_list);
extern int __android_log_write(int, const char *, const char *);

int __android_log_vprint(int priority, const char *tag, const char *format, va_list args) {
    char message[1025];
    if (!format) return -1;
    int length = vsnprintf(message, sizeof(message), format, args);
    if (length < 0 || (size_t)length >= sizeof(message)) return -1;
    return __android_log_write(priority, tag, message);
}

int __android_log_print(int priority, const char *tag, const char *format, ...) {
    va_list args;
    va_start(args, format);
    int result = __android_log_vprint(priority, tag, format, args);
    va_end(args);
    return result;
}
