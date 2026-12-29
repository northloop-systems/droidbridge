// EGL front end for a live viewer. Drawing itself is streamed by capture.c;
// this file reports the window, marks finished frames and reads the pointer.
extern long read(int,void*,unsigned long);
extern int open(const char*,int,...);
extern void *dlopen(const char*,int),*dlsym(void*,const char*);
extern int ANativeWindow_getWidth(void*),ANativeWindow_getHeight(void*);
typedef void *H;
static H window,context,drawing,reading;

// Tell the viewer when the app has given its window's buffers another size.
static void measure(void){
    static void (*size)(int,int);
    static int width,height;
    if(!window)return;
    int w=ANativeWindow_getWidth(window),h=ANativeWindow_getHeight(window);
    if(w<=0||h<=0||(w==width&&h==height))return;
    if(!size){
        H gles=dlopen("/fixture/libGLESv2.so",2);
        if(gles)*(H*)&size=dlsym(gles,"ddb_gl_size");
    }
    if(!size)return;
    if(width)size(w,h); // The viewer already knows the first size.
    width=w;height=h;
}


H eglGetDisplay(H native){return native?0:(H)1;}
unsigned eglInitialize(H d,int *major,int *minor){
    if(d!=(H)1)return 0;
    if(major)*major=1;
    if(minor)*minor=5;
    return 1;
}
unsigned eglTerminate(H d){return d==(H)1;}
unsigned eglChooseConfig(H d,const int *attrs,H *out,int max,int *count){
    if(d!=(H)1||!count)return 0;
    *count=1;
    if(out&&max>0)*out=(H)2;
    return 1;
}
static int problem=0x3000; // EGL_SUCCESS
H eglCreateContext(H d,H c,H share,const int *attrs){
    int version=1; // What it is unless the app says so.
    for(;attrs&&*attrs!=0x3038;attrs+=2)if(*attrs==0x3098)version=attrs[1];
    if(version>1)return (H)4;
    problem=0x3005; // EGL_BAD_CONFIG; there is no OpenGL ES 1.
    return 0;
}
H eglCreateWindowSurface(H d,H c,H w,const int *attrs){window=w;measure();return (H)3;}
H eglCreatePbufferSurface(H d,H c,const int *a){return (H)5;}
unsigned eglMakeCurrent(H d,H a,H b,H c){context=c;drawing=a;reading=b;measure();return 1;}
H eglGetCurrentContext(void){return context;}
H eglGetCurrentSurface(int which){return which==0x3059?drawing:reading;}
unsigned eglQuerySurface(H d,H s,int a,int *v){
    if(!v)return 0;
    *v=a==0x3057?ANativeWindow_getWidth(window):a==0x3056?ANativeWindow_getHeight(window):0;
    return 1;
}
unsigned eglDestroyContext(H d,H c){return 1;}
unsigned eglDestroySurface(H d,H s){return 1;}
unsigned eglGetConfigAttrib(H d,H c,int a,int *v){
    if(!v||d!=(H)1||c!=(H)2)return 0;
    switch(a){
    case 0x3020:*v=32;break;
    case 0x3021:case 0x3022:case 0x3023:case 0x3024:case 0x3026:*v=8;break;
    case 0x3025:*v=24;break;
    case 0x3027:*v=0x3038;break;
    case 0x3028:case 0x302e:*v=1;break;
    case 0x3033:*v=5;break;
    case 0x3040:*v=0x44;break;
    default:*v=0;
    }
    return 1;
}
int eglGetError(void){int last=problem;problem=0x3000;return last;}
H eglGetProcAddress(const char *n){return 0;}
const char *eglQueryString(H d,int a){return "";}
unsigned eglSurfaceAttrib(H d,H s,int a,int v){return 0;}
unsigned eglSwapInterval(H d,int i){return d==(H)1;}
unsigned eglSwapBuffers(H d,H s){
    static void (*swap)(void);
    if(!swap){
        H gles=dlopen("/fixture/libGLESv2.so",2);
        if(gles)*(H*)&swap=dlsym(gles,"ddb_gl_swap");
    }
    if(swap)swap();
    measure();
    return d==(H)1&&s==(H)3;
}

// One record per call. Pointer: action, x and y in window pixels
// (for the wheel, 0 and steps). Key: action 16
// or 17, then key code and character as raw bits; plain copies preserve them.
// Window: action 32, then its new width and height as raw bits.
int ddb_pointer_next(int *action,float *x,float *y){
    static int input=-1;
    static struct {int action;float x,y;} record;
    static unsigned have;
    if(input<0)input=open("/ddb-live/input",02004000); // O_RDONLY|O_NONBLOCK|O_CLOEXEC
    if(input<0)return 0;
    long n=read(input,(char*)&record+have,sizeof record-have);
    if(n<=0||(have+=n)<sizeof record)return 0;
    have=0;
    *action=record.action;*x=record.x;*y=record.y;
    return 1;
}
// libGLESv2 reaches these OpenSL identifiers through the EGL registry.
#define ID(name) static const unsigned id_##name[4]={__LINE__};const void *const SL_IID_##name=id_##name;
ID(ANDROIDCONFIGURATION)
ID(BUFFERQUEUE)
ID(RECORD)
ID(VOLUME)
