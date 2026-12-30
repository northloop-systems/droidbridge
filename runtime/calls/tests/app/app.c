// The pretend app's library. It uses JNI as Java's own header declares it.
#include <jni.h>
#include <pthread.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define NATIVE(type, name, ...) JNIEXPORT type JNICALL Java_app_Natives_##name(JNIEnv *env, jclass class, ##__VA_ARGS__)
#define E (*env)->
static JavaVM *vm;

// Values
NATIVE(jboolean, not, jboolean value) { return !value; }
NATIVE(jbyte, addByte, jbyte a, jbyte b) { return a + b; }
NATIVE(jchar, nextChar, jchar value) { return value + 1; }
NATIVE(jshort, addShort, jshort a, jshort b) { return a + b; }
NATIVE(jint, addInt, jint a, jint b) { return a + b; }
NATIVE(jlong, addLong, jlong a, jlong b) { return a + b; }
NATIVE(jfloat, halfFloat, jfloat value) { return value / 2; }
NATIVE(jdouble, halfDouble, jdouble value) { return value / 2; }
NATIVE(jstring, all, jboolean z, jbyte b, jchar c, jshort s, jint i, jlong j, jfloat f, jdouble d, jstring l,
    jint i2, jfloat f2, jlong j2, jdouble d2, jshort s2, jfloat f3, jdouble d3, jfloat f4, jdouble d4, jfloat f5, jbyte b2, jdouble d5, jfloat f6, jint i3) {
    char text[300];
    const char *word = E GetStringUTFChars(env, l, NULL);
    snprintf(text, sizeof text, "%d %d %d %d %d %ld %g %g %s %d %g %ld %g %d %g %g %g %g %g %d %g %g %d",
        z, b, c, s, i, (long)j, f, d, word, i2, f2, (long)j2, d2, s2, f3, d3, f4, d4, f5, b2, d5, f6, i3);
    E ReleaseStringUTFChars(env, l, word);
    return E NewStringUTF(env, text);
}
JNIEXPORT jobject JNICALL Java_app_Natives_self(JNIEnv *env, jobject self) { return self; }
NATIVE(jclass, own) { return class; }

// Calls of Java
#define CHECK(what) if (!(what)) return E NewStringUTF(env, #what)
static jboolean list_z(JNIEnv *env, int how, jobject o, jclass c, jmethodID m, ...) {
    va_list list; va_start(list, m);
    jboolean got = how == 0 ? E CallBooleanMethodV(env, o, m, list) : how == 1 ? E CallNonvirtualBooleanMethodV(env, o, c, m, list) : E CallStaticBooleanMethodV(env, c, m, list);
    va_end(list); return got;
}
#define LIST(type, letter, Name) static type list_##letter(JNIEnv *env, int how, jobject o, jclass c, jmethodID m, ...) { \
    va_list list; va_start(list, m); \
    type got = how == 0 ? E Call##Name##MethodV(env, o, m, list) : how == 1 ? E CallNonvirtual##Name##MethodV(env, o, c, m, list) : E CallStatic##Name##MethodV(env, c, m, list); \
    va_end(list); return got; }
LIST(jbyte, b, Byte) LIST(jchar, c, Char) LIST(jshort, s, Short) LIST(jint, i, Int) LIST(jlong, j, Long) LIST(jfloat, f, Float) LIST(jdouble, d, Double) LIST(jobject, l, Object)
static void list_v(JNIEnv *env, int how, jobject o, jclass c, jmethodID m, ...) {
    va_list list; va_start(list, m);
    if (how == 0) E CallVoidMethodV(env, o, m, list); else if (how == 1) E CallNonvirtualVoidMethodV(env, o, c, m, list); else E CallStaticVoidMethodV(env, c, m, list);
    va_end(list);
}
// Each of the nine ways to call a method that takes one value and gives one of the same kind.
#define NINE(Name, letter, member, Letter, sign, give, get) do { \
    jmethodID m = E GetMethodID(env, target, "call" Letter, "(" sign ")" sign), s = E GetStaticMethodID(env, target, "static" Letter, "(" sign ")" sign); \
    jvalue v = {.member = give}; \
    CHECK(E Call##Name##Method(env, object, m, give) == get); \
    CHECK(list_##letter(env, 0, object, NULL, m, give) == get); \
    CHECK(E Call##Name##MethodA(env, object, m, &v) == get); \
    CHECK(E CallNonvirtual##Name##Method(env, sub, target, m, give) == get); \
    CHECK(list_##letter(env, 1, sub, target, m, give) == get); \
    CHECK(E CallNonvirtual##Name##MethodA(env, sub, target, m, &v) == get); \
    CHECK(E CallStatic##Name##Method(env, target, s, give) == get); \
    CHECK(list_##letter(env, 2, NULL, target, s, give) == get); \
    CHECK(E CallStatic##Name##MethodA(env, target, s, &v) == get); \
} while (0)
static int is(JNIEnv *env, jobject text, const char *wanted) {
    const char *got = E GetStringUTFChars(env, text, NULL);
    int same = !strcmp(got, wanted);
    E ReleaseStringUTFChars(env, text, got);
    return same;
}
NATIVE(jstring, callEach, jobject object, jobject sub) {
    jclass target = E FindClass(env, "app/Target");
    NINE(Boolean, z, z, "Z", "Z", JNI_FALSE, JNI_TRUE);
    NINE(Byte, b, b, "B", "B", 127, -128);
    NINE(Char, c, c, "C", "C", 0xfffe, 0xffff);
    NINE(Short, s, s, "S", "S", -32768, 32767);
    NINE(Long, j, j, "J", "J", 1L << 50, -(1L << 50));
    NINE(Float, f, f, "F", "F", 3.5f, 1.75f);
    NINE(Double, d, d, "D", "D", 1e-300, 5e-301);

    jstring text = E NewStringUTF(env, "e8");
    jmethodID m = E GetMethodID(env, target, "callL", "(Ljava/lang/String;)Ljava/lang/String;"), s = E GetStaticMethodID(env, target, "staticL", "(Ljava/lang/String;)Ljava/lang/String;");
    jvalue one = {.l = text};
    CHECK(is(env, E CallObjectMethod(env, object, m, text), "e8!"));
    CHECK(is(env, list_l(env, 0, object, NULL, m, text), "e8!"));
    CHECK(is(env, E CallObjectMethodA(env, object, m, &one), "e8!"));
    CHECK(is(env, E CallNonvirtualObjectMethod(env, sub, target, m, text), "e8!"));
    CHECK(is(env, list_l(env, 1, sub, target, m, text), "e8!"));
    CHECK(is(env, E CallNonvirtualObjectMethodA(env, sub, target, m, &one), "e8!"));
    CHECK(is(env, E CallStaticObjectMethod(env, target, s, text), "e8?"));
    CHECK(is(env, list_l(env, 2, NULL, target, s, text), "e8?"));
    CHECK(is(env, E CallStaticObjectMethodA(env, target, s, &one), "e8?"));

    // More than there are registers for, of both kinds
    jmethodID many = E GetMethodID(env, target, "callI", "(IJFDLjava/lang/String;IFJIIDFFFFFFD)I"), nothing = E GetMethodID(env, target, "callV", "(I)V"), count = E GetStaticMethodID(env, target, "staticV", "()V");
#define ALL 7, (jlong)1099511627776, 1.5f, 2.5, text, -3, 0.5f, (jlong)1099511627777, 9, 1, 0.25, 0.1f, 0.2f, 0.3f, 0.4f, 0.5f, 1.5f, -9.75
    jvalue values[] = {{.i = 7}, {.j = 1099511627776}, {.f = 1.5f}, {.d = 2.5}, {.l = text}, {.i = -3}, {.f = 0.5f}, {.j = 1099511627777}, {.i = 9}, {.i = 1}, {.d = 0.25}, {.f = 0.1f}, {.f = 0.2f}, {.f = 0.3f}, {.f = 0.4f}, {.f = 0.5f}, {.f = 1.5f}, {.d = -9.75}};
    jvalue number = {.i = 3};
    CHECK(E CallIntMethod(env, object, many, ALL) == -7);
    E CallVoidMethod(env, object, nothing, 1);
    CHECK(list_i(env, 0, object, NULL, many, ALL) == -7);
    list_v(env, 0, object, NULL, nothing, 2);
    CHECK(E CallIntMethodA(env, object, many, values) == -7);
    E CallVoidMethodA(env, object, nothing, &number);
    jmethodID part = E GetStaticMethodID(env, target, "staticI", "(IF)I");
    CHECK(E CallStaticIntMethod(env, target, part, 10, 2.5) == 25);
    CHECK(list_i(env, 2, NULL, target, part, 10, 2.5) == 25);
    E CallNonvirtualVoidMethod(env, sub, target, nothing, 1);
    list_v(env, 1, sub, target, nothing, 1);
    E CallNonvirtualVoidMethodA(env, sub, target, nothing, &number);
    CHECK(E CallNonvirtualIntMethod(env, sub, target, many, ALL) == -7);
    CHECK(list_i(env, 1, sub, target, many, ALL) == -7);
    CHECK(E CallNonvirtualIntMethodA(env, sub, target, many, values) == -7);
    E CallStaticVoidMethod(env, target, count);
    list_v(env, 2, NULL, target, count);
    E CallStaticVoidMethodA(env, target, count, NULL);
    CHECK(!E ExceptionCheck(env));
    return E NewStringUTF(env, "good");
}
NATIVE(jstring, fields, jobject o) {
    char text[200];
    jclass t = E GetObjectClass(env, o);
#define FIELD(name, sign) jfieldID name = E GetFieldID(env, t, #name, sign), s##name = E GetStaticFieldID(env, t, "s" #name, sign)
    FIELD(z, "Z"); FIELD(b, "B"); FIELD(c, "C"); FIELD(s, "S"); FIELD(i, "I"); FIELD(j, "J"); FIELD(f, "F"); FIELD(d, "D"); FIELD(l, "Ljava/lang/String;");
    const char *word = E GetStringUTFChars(env, E GetObjectField(env, o, l), NULL);
    snprintf(text, sizeof text, "%d %d %d %d %d %ld %g %g %s", E GetBooleanField(env, o, z), E GetByteField(env, o, b), E GetCharField(env, o, c), E GetShortField(env, o, s),
        E GetIntField(env, o, i), (long)E GetLongField(env, o, j), E GetFloatField(env, o, f), E GetDoubleField(env, o, d), word);
    E SetBooleanField(env, o, z, JNI_FALSE); E SetByteField(env, o, b, 2); E SetCharField(env, o, c, 'd'); E SetShortField(env, o, s, -1); E SetIntField(env, o, i, -25); E SetLongField(env, o, j, -6);
    E SetFloatField(env, o, f, 1.75f); E SetDoubleField(env, o, d, 2.75); E SetObjectField(env, o, l, E NewStringUTF(env, "other"));
    E SetStaticBooleanField(env, t, sz, JNI_TRUE); E SetStaticByteField(env, t, sb, 3); E SetStaticCharField(env, t, sc, 'e'); E SetStaticShortField(env, t, ss, -4); E SetStaticIntField(env, t, si, -55); E SetStaticLongField(env, t, sj, -7);
    E SetStaticFloatField(env, t, sf, 1.25f); E SetStaticDoubleField(env, t, sd, 2.25); E SetStaticObjectField(env, t, sl, E NewStringUTF(env, "static"));
    int read = E GetStaticBooleanField(env, t, sz) == 1 && E GetStaticByteField(env, t, sb) == 3 && E GetStaticCharField(env, t, sc) == 'e' && E GetStaticShortField(env, t, ss) == -4 && E GetStaticIntField(env, t, si) == -55
        && E GetStaticLongField(env, t, sj) == -7 && E GetStaticFloatField(env, t, sf) == 1.25f && E GetStaticDoubleField(env, t, sd) == 2.25 && is(env, E GetStaticObjectField(env, t, sl), "static");
    return E NewStringUTF(env, read ? text : "static fields");
}
static jobject make(JNIEnv *env, jclass class, jmethodID method, ...) {
    va_list list; va_start(list, method);
    jobject made = E NewObjectV(env, class, method, list);
    va_end(list); return made;
}
NATIVE(jobject, make, jint number, jstring text, jdouble fraction) {
    jclass target = E FindClass(env, "app/Target");
    jmethodID start = E GetMethodID(env, target, "<init>", "(ILjava/lang/String;D)V");
    jvalue values[] = {{.i = number}, {.l = text}, {.d = fraction}};
    jobject all[] = {E NewObject(env, target, start, number, text, fraction), make(env, target, start, number, text, fraction), E NewObjectA(env, target, start, values)};
    for (int i = 0; i < 3; i++) if (!E IsInstanceOf(env, all[i], target)) return NULL;
    jmethodID show = E GetMethodID(env, target, "toString", "()Ljava/lang/String;");
    if (!is(env, E CallObjectMethod(env, all[0], show), "5x1.5") || !is(env, E CallObjectMethod(env, all[1], show), "5x1.5")) return NULL;
    return all[2];
}
NATIVE(jint, depth, jint left) {
    jclass target = E FindClass(env, "app/Target");
    return E CallStaticIntMethod(env, target, E GetStaticMethodID(env, target, "deeper", "(I)I"), left);
}
NATIVE(void, failing, jstring message) {
    const char *text = message ? E GetStringUTFChars(env, message, NULL) : NULL;
    E ThrowNew(env, E FindClass(env, "java/lang/IllegalArgumentException"), text);
}
NATIVE(jstring, caught, jobject target) {
    jclass type = E GetObjectClass(env, target);
    E CallStaticVoidMethod(env, type, E GetStaticMethodID(env, type, "fail", "(Ljava/lang/String;)V"), E NewStringUTF(env, "from Java"));
    jthrowable thrown = E ExceptionOccurred(env);
    if (!thrown || !E ExceptionCheck(env)) return NULL;
    E ExceptionClear(env);
    if (E ExceptionCheck(env)) return NULL;
    // A method that is not there is an exception too.
    if (E GetMethodID(env, type, "missing", "()V") || !E ExceptionCheck(env)) return NULL;
    E ExceptionClear(env);
    jstring message = E CallObjectMethod(env, thrown, E GetMethodID(env, E GetObjectClass(env, thrown), "getMessage", "()Ljava/lang/String;"));
    return is(env, message, "from Java") ? E NewStringUTF(env, "caught from Java") : NULL;
}
NATIVE(jint, reflected, jobject method, jobject constructor, jobject field, jobject target) {
    jclass type = E GetObjectClass(env, target);
    jobject made = E NewObject(env, type, E FromReflectedMethod(env, constructor), 1, NULL, 0.5);
    E SetIntField(env, made, E FromReflectedField(env, field), 5);
    return E CallIntMethod(env, target, E FromReflectedMethod(env, method), 7) + E GetIntField(env, made, E GetFieldID(env, type, "i", "I"));
}

NATIVE(void, loads, jstring how, jstring what, jobject reflected) {
    jclass system = E FindClass(env, "java/lang/System");
    const char *name = E GetStringUTFChars(env, how, NULL);
    jmethodID method = reflected ? E FromReflectedMethod(env, reflected) : E GetStaticMethodID(env, system, name, "(Ljava/lang/String;)V");
    E CallStaticVoidMethod(env, system, method, what);
}

// Strings and arrays
NATIVE(jstring, copy, jstring text) {
    jboolean copied = 5;
    const jchar *chars = E GetStringChars(env, text, &copied);
    jstring new = copied == JNI_TRUE ? E NewString(env, chars, E GetStringLength(env, text)) : NULL;
    E ReleaseStringChars(env, text, chars);
    chars = E GetStringCritical(env, text, NULL);
    if (E GetStringLength(env, text) && chars[0] == 0xffff) new = NULL;
    E ReleaseStringCritical(env, text, chars);
    return new;
}
NATIVE(jstring, copyUtf, jstring text) {
    const char *chars = E GetStringUTFChars(env, text, NULL);
    if ((jsize)strlen(chars) != E GetStringUTFLength(env, text)) return NULL;
    jstring new = E NewStringUTF(env, chars);
    E ReleaseStringUTFChars(env, text, chars);
    return new;
}
NATIVE(jint, lengthUtf, jstring text) { return E GetStringUTFLength(env, text); }
NATIVE(jstring, part, jstring text, jint start, jint count, jboolean utf) {
    size_t size = count < 0 ? 8 : count * 3 + 1;
    void *to = calloc(size, 2);
    if (utf) E GetStringUTFRegion(env, text, start, count, to); else E GetStringRegion(env, text, start, count, to);
    jstring new = E ExceptionCheck(env) ? NULL : utf ? E NewStringUTF(env, to) : E NewString(env, to, count);
    free(to);
    return new;
}
#define TWICE(Name, type, array) do { \
    jsize count = E GetArrayLength(env, array); \
    type *all = E Get##Name##ArrayElements(env, array, NULL); \
    for (jsize n = 0; n < count; n++) all[n] = all[n] + all[n]; \
    E Release##Name##ArrayElements(env, array, all, 0); \
} while (0)
NATIVE(void, twice, jbooleanArray z, jbyteArray b, jcharArray c, jshortArray s, jintArray i, jlongArray j, jfloatArray f, jdoubleArray d) {
    jboolean copied = 5, *all = E GetPrimitiveArrayCritical(env, z, &copied);
    for (jsize n = 0; n < E GetArrayLength(env, z); n++) all[n] = !all[n];
    E ReleasePrimitiveArrayCritical(env, z, all, 0);
    TWICE(Byte, jbyte, b); TWICE(Char, jchar, c); TWICE(Short, jshort, s); TWICE(Int, jint, i); TWICE(Long, jlong, j); TWICE(Float, jfloat, f); TWICE(Double, jdouble, d);
}
NATIVE(void, onlyLooks, jintArray values, jint mode) {
    jint *all = E GetIntArrayElements(env, values, NULL);
    all[0] = 9;
    E ReleaseIntArrayElements(env, values, all, mode);
    if (mode == JNI_COMMIT) { all[1] = 9; E ReleaseIntArrayElements(env, values, all, JNI_ABORT); }
}
NATIVE(jintArray, region, jintArray values, jint start, jint count) {
    jint *all = malloc((count + 1) * sizeof *all);
    E GetIntArrayRegion(env, values, start, count, all);
    jintArray new = NULL;
    if (!E ExceptionCheck(env)) { new = E NewIntArray(env, count); E SetIntArrayRegion(env, new, 0, count, all); }
    free(all);
    return new;
}
NATIVE(void, setRegion, jbyteArray values, jint start, jint count) {
    jbyte *all = malloc(count);
    for (jint n = 0; n < count; n++) all[n] = n + start;
    E SetByteArrayRegion(env, values, start, count, all);
    free(all);
}
NATIVE(jobjectArray, objects, jobject first, jint count) {
    jobjectArray all = E NewObjectArray(env, count, E FindClass(env, "java/lang/Object"), first);
    E SetObjectArrayElement(env, all, count - 1, NULL);
    return E IsSameObject(env, E GetObjectArrayElement(env, all, 0), first) ? all : NULL;
}

// The rest
NATIVE(jstring, missingClass, jstring name) {
    const char *text = E GetStringUTFChars(env, name, NULL);
    jclass found = E FindClass(env, text);
    if (found) return E NewStringUTF(env, "good");
    jthrowable thrown = E ExceptionOccurred(env);
    E ExceptionClear(env);
    if (!E IsInstanceOf(env, thrown, E FindClass(env, "java/lang/NoClassDefFoundError"))) return NULL;
    return E CallObjectMethod(env, thrown, E GetMethodID(env, E GetObjectClass(env, thrown), "getMessage", "()Ljava/lang/String;"));
}
static unsigned char *given; static size_t given_size;
NATIVE(jobject, give, jint size) {
    if (!given) {
        // Not at the start of a page, with something around it.
        given = malloc(size + 2); given[0] = given[size + 1] = 0x55; given_size = size;
    }
    for (jint n = 0; n < size; n++) given[n + 1] = n;
    return E NewDirectByteBuffer(env, given + 1, size);
}
NATIVE(jint, sum, jobject buffer) {
    const unsigned char *all = E GetDirectBufferAddress(env, buffer);
    if (!all) return -1;
    if (given && all != given + 1) return -2;
    jint sum = 0;
    for (jlong n = 0; n < E GetDirectBufferCapacity(env, buffer) && n < (given ? (jlong)given_size : 100); n += given ? 1000 : 1) sum += all[n];
    if (!given) return sum;
    sum = 0;
    for (size_t n = 0; n < given_size; n++) sum += all[n];
    return sum;
}
NATIVE(void, fill, jint value) { memset(given + 1, value, given_size); }
NATIVE(void, release) {
    if (given[0] != 0x55 || given[given_size + 1] != 0x55) abort();
    free(given); given = NULL;
}
struct visit { jobject target; jmethodID method; int number; };
static void *visit(void *data) {
    struct visit *visit = data;
    JNIEnv *env = NULL;
    char name[20];
    snprintf(name, sizeof name, "app %d", visit->number);
    JavaVMAttachArgs wanted = {JNI_VERSION_1_6, name, NULL};
    if ((*vm)->GetEnv(vm, (void **)&env, JNI_VERSION_1_6) != JNI_EDETACHED || env) return NULL;
    if ((visit->number % 2 ? (*vm)->AttachCurrentThread(vm, (void **)&env, &wanted) : (*vm)->AttachCurrentThreadAsDaemon(vm, (void **)&env, &wanted)) != JNI_OK) return NULL;
    // A second time does nothing.
    JNIEnv *again = NULL;
    if ((*vm)->AttachCurrentThread(vm, (void **)&again, NULL) != JNI_OK || again != env || (*vm)->GetEnv(vm, (void **)&again, JNI_VERSION_1_6) != JNI_OK) return NULL;
    E CallVoidMethod(env, visit->target, visit->method, visit->number);
    if (E ExceptionCheck(env)) { E ExceptionDescribe(env); return NULL; }
    // Some forget to detach.
    if (visit->number % 3 && ((*vm)->DetachCurrentThread(vm) != JNI_OK || (*vm)->GetEnv(vm, (void **)&env, JNI_VERSION_1_6) != JNI_EDETACHED)) return NULL;
    return data;
}
NATIVE(jboolean, threads, jint count, jobject target) {
    target = E NewGlobalRef(env, target);
    jmethodID method = E GetMethodID(env, E GetObjectClass(env, target), "visit", "(I)V");
    pthread_t threads[count]; struct visit visits[count];
    for (int i = 0; i < count; i++) { visits[i] = (struct visit){target, method, i}; if (pthread_create(&threads[i], NULL, visit, &visits[i])) return JNI_FALSE; }
    jboolean good = JNI_TRUE;
    for (int i = 0; i < count; i++) { void *result; pthread_join(threads[i], &result); good &= result != NULL; }
    E DeleteGlobalRef(env, target);
    return good;
}
static jint ten_more(JNIEnv *env, jclass class, jint value) { return value + 10; }
static jint hundred_more(JNIEnv *env, jclass class, jint value) { return value + 100; }
NATIVE(jint, version) { return E GetVersion(env) >= JNI_VERSION_1_6 ? JNI_VERSION_1_6 : 0; }
NATIVE(jboolean, references, jobject object) {
    if (E PushLocalFrame(env, 10)) return JNI_FALSE;
    jobject global = E NewGlobalRef(env, object), local = E NewLocalRef(env, object), weak = E NewWeakGlobalRef(env, object);
    jboolean good = E IsSameObject(env, global, local) && E IsSameObject(env, weak, object) && !E IsSameObject(env, object, class) && E GetObjectRefType(env, global) == JNIGlobalRefType && E GetObjectRefType(env, local) == JNILocalRefType;
    E DeleteLocalRef(env, local); E DeleteGlobalRef(env, global); E DeleteWeakGlobalRef(env, weak);
    if (E MonitorEnter(env, object) || E MonitorExit(env, object)) return JNI_FALSE;
    jobject kept = E PopLocalFrame(env, object);
    jclass type = E GetObjectClass(env, class);
    JavaVM *same = NULL;
    return good && E IsSameObject(env, kept, object) && E IsAssignableFrom(env, type, E GetSuperclass(env, type)) && !E GetJavaVM(env, &same) && same == vm && !E EnsureLocalCapacity(env, 100)
        && E GetObjectRefType(env, NULL) == JNIInvalidRefType;
}
NATIVE(jlong, nothing, jlong value) { return value; }
NATIVE(void, bytes, jbyteArray values) { E ReleaseByteArrayElements(env, values, E GetByteArrayElements(env, values, NULL), 0); }

JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM *new, void *reserved) {
    JNIEnv *env;
    vm = new;
    if ((*vm)->GetEnv(vm, (void **)&env, JNI_VERSION_1_6) != JNI_OK) return -1;
    JNINativeMethod methods[] = {{"registered", "(I)I", (void *)ten_more}, {"registeredTwice", "!(I)I", (void *)ten_more}}, second = {"registeredTwice", "(I)I", (void *)hundred_more};
    jclass class = E FindClass(env, "app/Natives");
    if (!class || E RegisterNatives(env, class, methods, 2) || E RegisterNatives(env, class, &second, 1)) return -1;
    return JNI_VERSION_1_6;
}
