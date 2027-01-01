// Live window for replay.cpp: reads GL commands from DIR/gl as a guest issues
// them, shows each finished frame and writes pointer and key records to DIR/input.
#pragma once
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES3/gl3.h>
#include <GLES2/gl2ext.h>
#include "clipboard.hpp"
#include "keys.hpp"
#include <X11/XKBlib.h>
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <algorithm>
#include <array>
#include <chrono>
#include <csignal>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <ctime>
#include <fcntl.h>
#include <iostream>
#include <optional>
#include <poll.h>
#include <stdexcept>
#include <string>
#include <unistd.h>
#include <vector>

class Live {
    static inline volatile std::sig_atomic_t wantShot=0;
    std::string dir,title;
    int width,height,outWidth,outHeight;
    int toldWidth,toldHeight; // The last window size the app was told.
    std::chrono::steady_clock::time_point resized{};
    GLuint screenColor=0,screenDepth=0;
    int commands=-1,input=-1,answers=-1;
    Display *x=nullptr;
    Window win=0;
    Atom closing=0;
    std::optional<Clipboard> clipboard;
    EGLDisplay egl=nullptr;
    EGLSurface surface=nullptr;
    GLuint screenBuffer=0;
    // A graphics card that cannot draw on this X server draws here, and the
    // finished picture is copied into the window.
    bool copied=false,swapped=false;
    GLuint copyBuffer=0,copyColor=0;
    int copyWidth=0,copyHeight=0;
    std::vector<unsigned char> copy;
    std::vector<char> data=std::vector<char>(1<<22);
    size_t begin=0,end=0;
    bool pressed=false,shown=false;
    std::array<int,256> held{}; // Android key sent for each X key that is down.

    static void need(bool ok,const char *what){if(!ok)throw std::runtime_error(what);}

    struct Area {int x,y,w,h;};
    Area area() const {
        double scale=std::min(double(outWidth)/width,double(outHeight)/height);
        int w=std::max(1,int(width*scale)),h=std::max(1,int(height*scale));
        return {(outWidth-w)/2,(outHeight-h)/2,w,h};
    }
    /// Actions of Android's MotionEvent.
    enum {Down=0,Up=1,Drag=2,Hover=7,Scroll=8};
    /// Turn the wheel by one step where the pointer is.
    void scroll(float steps) const {
        struct {int32_t action;float x,y;} record={Scroll,0,steps};
        if(write(input,&record,sizeof record)<0)return; // Full: drop this event.
    }
    void send(int action,int px,int py) const {
        auto a=area();
        struct {int32_t action;float x,y;} record={action,
            std::clamp((px-a.x)*float(width)/a.w,0.f,float(width-1)),
            std::clamp((py-a.y)*float(height)/a.h,0.f,float(height-1))};
        static_assert(sizeof record==12);
        if(write(input,&record,sizeof record)<0)return; // Full: drop this event.
    }
    /// Key records reuse the pointer layout: Android key and meta state, then
    /// the character the key types.
    void sendKey(bool down,int key,unsigned state,uint32_t character) const {
        uint32_t meta=(state&ShiftMask?0x41:0)|(state&Mod1Mask?0x12:0)|(state&ControlMask?0x3000:0);
        struct {int32_t action;uint32_t key,character;} record={down?16:17,uint32_t(key)|meta<<16,character};
        static_assert(sizeof record==12);
        if(write(input,&record,sizeof record)<0)return; // Full: drop this event.
    }
    void key(XKeyEvent &e) {
        int &sent=held[e.keycode&255];
        if(e.type==KeyRelease){
            if(sent)sendKey(false,sent,e.state,0);
            sent=0;
            return;
        }
        char text[8];
        KeySym symbol=NoSymbol;
        XLookupString(&e,text,sizeof text,&symbol,nullptr);
        // Shift must not turn a digit or punctuation key into another key.
        // Requests to the audio player: quieter, louder, list the devices.
        if(symbol>=XK_F8&&symbol<=XK_F10&&!sent){
            const char *names[]={"/volume-down","/volume-up","/pick-audio"};
            close(open((dir+names[symbol-XK_F8]).c_str(),O_WRONLY|O_CREAT|O_CLOEXEC,0600));
            return;
        }
        int key=sent?sent:androidKey(XLookupKeysym(&e,0));
        if(symbol>=XK_KP_0&&symbol<=XK_KP_9&&!sent)key=androidKey(symbol);
        uint32_t character=e.state&(ControlMask|Mod1Mask)?0:typedCharacter(symbol);
        // Keys without an Android code still type; Android calls them unknown.
        if(!key&&!character)return;
        sent=key;
        sendKey(true,key,e.state,character);
    }
    void releaseKeys() {
        for(int &sent:held){if(sent)sendKey(false,sent,0,0);sent=0;}
    }
    void events() {
        bool moved=false;
        int mx=0,my=0;
        while(XPending(x)){
            XEvent e;
            XNextEvent(x,&e);
            clipboard->see(e);
            if(e.type==ClientMessage&&Atom(e.xclient.data.l[0])==closing){
                // Before the pipes close, since the app may end because of that.
                close(open((dir+"/closed").c_str(),O_WRONLY|O_CREAT|O_CLOEXEC,0600));
                leave();
                std::exit(0);
            }
            if(e.type==ConfigureNotify){
                outWidth=std::max(1,e.xconfigure.width);
                outHeight=std::max(1,e.xconfigure.height);
                resized=std::chrono::steady_clock::now();
            }
            if(e.type==Expose&&shown)show();
            if(e.type==KeyPress||e.type==KeyRelease)key(e.xkey);
            if(e.type==MappingNotify)XRefreshKeyboardMapping(&e.xmapping);
            if(e.type==FocusOut)releaseKeys();
            if(e.type==MotionNotify){moved=true;mx=e.xmotion.x;my=e.xmotion.y;}
            if(e.type==ButtonPress&&(e.xbutton.button==4||e.xbutton.button==5))scroll(e.xbutton.button==4?1:-1);
            if(e.type==ButtonPress&&e.xbutton.button==1&&!pressed){
                auto a=area();
                int dx=e.xbutton.x-a.x,dy=e.xbutton.y-a.y;
                if(dx>=0&&dy>=0&&dx<a.w&&dy<a.h){moved=false;pressed=true;send(Down,e.xbutton.x,e.xbutton.y);}
            }
            if(e.type==ButtonRelease&&e.xbutton.button==1&&pressed){
                if(moved){send(Drag,mx,my);moved=false;}
                pressed=false;
                send(Up,e.xbutton.x,e.xbutton.y);
            }
        }
        if(moved)send(pressed?Drag:Hover,mx,my);
    }
    /// Once the user has finished resizing the window, tell the app. If it then
    /// draws at that size, `resize` follows; until then its picture is scaled.
    void tellSize() {
        if(outWidth==toldWidth&&outHeight==toldHeight)return;
        if(std::chrono::steady_clock::now()-resized<std::chrono::milliseconds(200))return;
        double scale=std::min({1.,4096./outWidth,4096./outHeight});
        struct {int32_t action;uint32_t width,height;} record={32,uint32_t(std::max(1.,outWidth*scale)),uint32_t(std::max(1.,outHeight*scale))};
        static_assert(sizeof record==12);
        if(write(input,&record,sizeof record)<0)return; // Full: try again next frame.
        toldWidth=outWidth;toldHeight=outHeight;
    }
    /// Give the guest's default framebuffer a new, empty image.
    void allocate() {
        GLint texture,renderbuffer,read,draw;
        glGetIntegerv(GL_TEXTURE_BINDING_2D,&texture);
        glGetIntegerv(GL_RENDERBUFFER_BINDING,&renderbuffer);
        glGetIntegerv(GL_READ_FRAMEBUFFER_BINDING,&read);
        glGetIntegerv(GL_DRAW_FRAMEBUFFER_BINDING,&draw);
        glDeleteTextures(1,&screenColor);
        glDeleteRenderbuffers(1,&screenDepth);
        glGenTextures(1,&screenColor);
        glBindTexture(GL_TEXTURE_2D,screenColor);
        glTexStorage2D(GL_TEXTURE_2D,1,GL_RGBA8,width,height);
        glGenRenderbuffers(1,&screenDepth);
        glBindRenderbuffer(GL_RENDERBUFFER,screenDepth);
        glRenderbufferStorage(GL_RENDERBUFFER,GL_DEPTH24_STENCIL8,width,height);
        glBindFramebuffer(GL_FRAMEBUFFER,screenBuffer);
        glFramebufferTexture2D(GL_FRAMEBUFFER,GL_COLOR_ATTACHMENT0,GL_TEXTURE_2D,screenColor,0);
        glFramebufferRenderbuffer(GL_FRAMEBUFFER,GL_DEPTH_STENCIL_ATTACHMENT,GL_RENDERBUFFER,screenDepth);
        need(glCheckFramebufferStatus(GL_FRAMEBUFFER)==GL_FRAMEBUFFER_COMPLETE,"screen buffer incomplete");
        glBindTexture(GL_TEXTURE_2D,texture);
        glBindRenderbuffer(GL_RENDERBUFFER,renderbuffer);
        glBindFramebuffer(GL_READ_FRAMEBUFFER,read);
        glBindFramebuffer(GL_DRAW_FRAMEBUFFER,draw);
    }
    /// Draws without a graphics card, on the processor.
    static bool software() {
        auto name=reinterpret_cast<const char*>(glGetString(GL_RENDERER));
        return !name||strstr(name,"llvmpipe")||strstr(name,"softpipe")||strstr(name,"swrast");
    }
    /// Use a graphics card without the X server. Invisible screens, such as Xvfb,
    /// and remote ones have none of their own.
    bool useCard() {
        auto devices=reinterpret_cast<PFNEGLQUERYDEVICESEXTPROC>(eglGetProcAddress("eglQueryDevicesEXT"));
        EGLDeviceEXT found[16];
        EGLint count=0;
        if(!devices||!devices(16,found,&count))return false;
        for(int i=0;i<count;i++){
            auto display=eglGetPlatformDisplay(EGL_PLATFORM_DEVICE_EXT,found[i],nullptr);
            if(!display||!eglInitialize(display,nullptr,nullptr))continue;
            EGLint attrs[]={EGL_SURFACE_TYPE,EGL_PBUFFER_BIT,EGL_RENDERABLE_TYPE,EGL_OPENGL_ES3_BIT,
                EGL_RED_SIZE,8,EGL_GREEN_SIZE,8,EGL_BLUE_SIZE,8,EGL_NONE};
            EGLint version[]={EGL_CONTEXT_CLIENT_VERSION,3,EGL_NONE},one[]={EGL_WIDTH,1,EGL_HEIGHT,1,EGL_NONE};
            EGLConfig config;
            EGLint configs=0;
            if(eglChooseConfig(display,attrs,&config,1,&configs)&&configs){
                auto small=eglCreatePbufferSurface(display,config,one);
                auto context=eglCreateContext(display,config,EGL_NO_CONTEXT,version);
                if(small&&context&&eglMakeCurrent(display,small,small,context)&&!software()){
                    egl=display;surface=small;
                    return copied=true;
                }
            }
            eglMakeCurrent(display,EGL_NO_SURFACE,EGL_NO_SURFACE,EGL_NO_CONTEXT);
            eglTerminate(display);
        }
        return false;
    }
    /// Make the picture for the window as large as that is now.
    void sizeCopy() {
        if(copyWidth==outWidth&&copyHeight==outHeight)return;
        GLint renderbuffer;
        glGetIntegerv(GL_RENDERBUFFER_BINDING,&renderbuffer);
        if(!copyBuffer){glGenFramebuffers(1,&copyBuffer);glGenRenderbuffers(1,&copyColor);}
        glBindRenderbuffer(GL_RENDERBUFFER,copyColor);
        glRenderbufferStorage(GL_RENDERBUFFER,GL_RGBA8,outWidth,outHeight);
        glBindRenderbuffer(GL_RENDERBUFFER,renderbuffer);
        glBindFramebuffer(GL_DRAW_FRAMEBUFFER,copyBuffer);
        glFramebufferRenderbuffer(GL_DRAW_FRAMEBUFFER,GL_COLOR_ATTACHMENT0,GL_RENDERBUFFER,copyColor);
        copyWidth=outWidth;copyHeight=outHeight;
        copy.resize(size_t(outWidth)*outHeight*4);
    }
    /// Put the finished picture, which is upside down for OpenGL, into the window.
    void present() {
        GLint pack[4],buffer;
        const GLenum packing[]={GL_PACK_ALIGNMENT,GL_PACK_ROW_LENGTH,GL_PACK_SKIP_ROWS,GL_PACK_SKIP_PIXELS};
        for(int i=0;i<4;i++){glGetIntegerv(packing[i],&pack[i]);glPixelStorei(packing[i],i?0:4);}
        glGetIntegerv(GL_PIXEL_PACK_BUFFER_BINDING,&buffer);
        glBindBuffer(GL_PIXEL_PACK_BUFFER,0);
        glBindFramebuffer(GL_READ_FRAMEBUFFER,copyBuffer);
        glReadPixels(0,0,outWidth,outHeight,swapped?GL_BGRA_EXT:GL_RGBA,GL_UNSIGNED_BYTE,copy.data());
        glBindBuffer(GL_PIXEL_PACK_BUFFER,buffer);
        for(int i=0;i<4;i++)glPixelStorei(packing[i],pack[i]);
        if(!swapped)for(size_t i=0;i<copy.size();i+=4)std::swap(copy[i],copy[i+2]);
        int screen=DefaultScreen(x);
        auto image=XCreateImage(x,DefaultVisual(x,screen),DefaultDepth(x,screen),ZPixmap,0,
            reinterpret_cast<char*>(copy.data()),outWidth,outHeight,32,0);
        if(!image)return;
        image->byte_order=LSBFirst;
        XPutImage(x,win,DefaultGC(x,screen),image,0,0,0,0,outWidth,outHeight);
        XFlush(x);
        image->data=nullptr; // It belongs to `copy`.
        XDestroyImage(image);
    }
    void show() {
        GLint read,draw;
        GLboolean mask[4],scissor=glIsEnabled(GL_SCISSOR_TEST);
        GLfloat color[4];
        glGetIntegerv(GL_READ_FRAMEBUFFER_BINDING,&read);
        glGetIntegerv(GL_DRAW_FRAMEBUFFER_BINDING,&draw);
        glGetBooleanv(GL_COLOR_WRITEMASK,mask);
        glGetFloatv(GL_COLOR_CLEAR_VALUE,color);
        glDisable(GL_SCISSOR_TEST);
        glColorMask(1,1,1,1);
        glClearColor(0,0,0,1);
        if(copied)sizeCopy();
        glBindFramebuffer(GL_READ_FRAMEBUFFER,screenBuffer);
        glBindFramebuffer(GL_DRAW_FRAMEBUFFER,copied?copyBuffer:0);
        glClear(GL_COLOR_BUFFER_BIT);
        auto a=area();
        if(copied)glBlitFramebuffer(0,0,width,height,a.x,a.y+a.h,a.x+a.w,a.y,GL_COLOR_BUFFER_BIT,GL_LINEAR);
        else glBlitFramebuffer(0,0,width,height,a.x,outHeight-a.y-a.h,a.x+a.w,outHeight-a.y,GL_COLOR_BUFFER_BIT,GL_LINEAR);
        if(copied)present();else eglSwapBuffers(egl,surface);
        glBindFramebuffer(GL_READ_FRAMEBUFFER,read);
        glBindFramebuffer(GL_DRAW_FRAMEBUFFER,draw);
        glColorMask(mask[0],mask[1],mask[2],mask[3]);
        glClearColor(color[0],color[1],color[2],color[3]);
        if(scissor)glEnable(GL_SCISSOR_TEST);
    }
    /// SIGUSR1 saves the current frame, for bug reports.
    void shot() {
        GLint read;
        std::vector<unsigned char> pixels(size_t(width)*height*4);
        glGetIntegerv(GL_READ_FRAMEBUFFER_BINDING,&read);
        glBindFramebuffer(GL_READ_FRAMEBUFFER,screenBuffer);
        glPixelStorei(GL_PACK_ALIGNMENT,1);
        glReadPixels(0,0,width,height,GL_RGBA,GL_UNSIGNED_BYTE,pixels.data());
        glBindFramebuffer(GL_READ_FRAMEBUFFER,read);
        std::string path=dir+"/shot.ppm",partial=path+".part";
        FILE *f=fopen(partial.c_str(),"wb");
        if(!f)return;
        fprintf(f,"P6\n%d %d\n255\n",width,height);
        for(int row=height-1;row>=0;row--)for(int i=0;i<width;i++)fwrite(&pixels[4*(size_t(row)*width+i)],1,3,f);
        fclose(f);
        rename(partial.c_str(),path.c_str());
    }
    /// Wait for more commands while keeping the window responsive.
    bool fill() {
        if(begin){memmove(data.data(),data.data()+begin,end-begin);end-=begin;begin=0;}
        if(end==data.size())data.resize(data.size()*2);
        while(true){
            events();
            if(wantShot){wantShot=0;shot();}
            clipboard->work();
            // The answer to that may be there already.
            if(XPending(x))continue;
            pollfd fds[]={{commands,POLLIN,0},{ConnectionNumber(x),POLLIN,0},{clipboard->descriptor(),POLLIN,0}};
            if(poll(fds,3,-1)<0){if(errno==EINTR)continue;return false;}
            if(fds[1].revents&(POLLERR|POLLHUP))return false;
            if(fds[0].revents&POLLIN){
                ssize_t n=read(commands,data.data()+end,data.size()-end);
                if(n>0){end+=n;return true;}
                if(n==0)return false;
            } else if(fds[0].revents&(POLLHUP|POLLERR))return false;
        }
    }
    std::chrono::steady_clock::time_point last=std::chrono::steady_clock::now();
    size_t received=0;
public:
    std::vector<unsigned char> payload;

    Live(std::string where,std::string name,int w,int h):dir(where),title(name),width(w),height(h),outWidth(w),outHeight(h),toldWidth(w),toldHeight(h) {
        commands=open((dir+"/gl").c_str(),O_RDONLY|O_NONBLOCK|O_CLOEXEC);
        input=open((dir+"/input").c_str(),O_RDWR|O_NONBLOCK|O_CLOEXEC);
        answers=open((dir+"/gl-answer").c_str(),O_RDWR|O_CLOEXEC);
        need(commands>=0&&input>=0&&answers>=0,"missing gl or input pipe");
        fcntl(commands,F_SETPIPE_SZ,1<<20);
        std::signal(SIGUSR1,[](int){wantShot=1;});
        x=XOpenDisplay(nullptr);
        need(x,"no X display");
        egl=eglGetPlatformDisplay(EGL_PLATFORM_X11_KHR,x,nullptr);
        need(eglInitialize(egl,nullptr,nullptr),"eglInitialize failed");
        eglBindAPI(EGL_OPENGL_ES_API);
        EGLint attrs[]={EGL_SURFACE_TYPE,EGL_WINDOW_BIT,EGL_RENDERABLE_TYPE,EGL_OPENGL_ES3_BIT,
            EGL_RED_SIZE,8,EGL_GREEN_SIZE,8,EGL_BLUE_SIZE,8,EGL_NONE};
        EGLConfig configs[64],config=nullptr;
        EGLint count=0;
        need(eglChooseConfig(egl,attrs,configs,64,&count)&&count,"missing EGL config");
        auto normal=XVisualIDFromVisual(DefaultVisual(x,DefaultScreen(x)));
        for(int i=0;i<count&&!config;i++){
            EGLint id;
            if(eglGetConfigAttrib(egl,configs[i],EGL_NATIVE_VISUAL_ID,&id)&&VisualID(id)==normal)config=configs[i];
        }
        need(config,"no EGL config for the default visual");
        win=XCreateSimpleWindow(x,DefaultRootWindow(x),0,0,w,h,0,0,0);
        XSelectInput(x,win,ExposureMask|StructureNotifyMask|ButtonPressMask|ButtonReleaseMask|PointerMotionMask|
            KeyPressMask|KeyReleaseMask|FocusChangeMask);
        XkbSetDetectableAutoRepeat(x,True,nullptr);
        closing=XInternAtom(x,"WM_DELETE_WINDOW",False);
        XSetWMProtocols(x,win,&closing,1);
        XClassHint hint{const_cast<char*>("droidbridge"),const_cast<char*>("DroidBridge")};
        XSetClassHint(x,win,&hint);
        XStoreName(x,win,(title+" - loading...").c_str());
        clipboard.emplace(dir,x,win);
        if(!getenv("DDB_HIDDEN"))XMapWindow(x,win);
        surface=eglCreateWindowSurface(egl,config,win,nullptr);
        EGLint version[]={EGL_CONTEXT_CLIENT_VERSION,3,EGL_NONE};
        auto context=eglCreateContext(egl,config,EGL_NO_CONTEXT,version);
        need(surface&&context&&eglMakeCurrent(egl,surface,surface,context),"eglMakeCurrent failed");
        // Who sets Mesa's variable wants to draw on the processor. The picture
        // is copied as four bytes a pixel, in the order that nearly all have.
        auto visual=DefaultVisual(x,DefaultScreen(x));
        if(software()&&!getenv("LIBGL_ALWAYS_SOFTWARE")&&DefaultDepth(x,DefaultScreen(x))==24&&visual->red_mask==0xff0000&&visual->blue_mask==0xff){
            auto slow=egl;auto slowSurface=surface;
            if(useCard()){eglDestroyContext(slow,context);eglDestroySurface(slow,slowSurface);eglTerminate(slow);}
            else need(eglMakeCurrent(egl,surface,surface,context),"eglMakeCurrent failed");
        }
        // Presenting never blocks, so frames cannot pile up in the pipe.
        eglSwapInterval(egl,0);
        std::cerr<<glGetString(GL_RENDERER)<<" "<<glGetString(GL_VERSION)<<'\n';
        auto extensions=reinterpret_cast<const char*>(glGetString(GL_EXTENSIONS));
        if(extensions&&strstr(extensions,"GL_KHR_texture_compression_astc_ldr"))
            close(open((dir+"/astc").c_str(),O_WRONLY|O_CREAT|O_CLOEXEC,0600));
        swapped=extensions&&strstr(extensions,"GL_EXT_read_format_bgra");
        glGenFramebuffers(1,&screenBuffer);
        allocate();
        glBindFramebuffer(GL_FRAMEBUFFER,screenBuffer);
        glViewport(0,0,w,h);
        glClear(GL_COLOR_BUFFER_BIT);
        show();
    }
    /// The app has asked something, and waits for this.
    void answer(const std::string &text) {
        uint32_t size=text.size();
        std::string all(reinterpret_cast<char*>(&size),sizeof size);
        all+=text;
        for(size_t done=0;done<all.size();) {
            ssize_t n=write(answers,all.data()+done,all.size()-done);
            if(n<=0){
                if(errno==EINTR)continue;
                need(false,"cannot answer the app");
            }
            done+=n;
        }
    }
    /// The app now draws frames of this size.
    void resize(int w,int h) {
        need(w>0&&h>0&&w<=4096&&h<=4096,"bad frame size");
        width=w;height=h;
        allocate();
    }
    /// The guest's default framebuffer.
    GLuint screen() const {return screenBuffer;}

    /// The window is about to close.
    void leave() {
        XUnmapWindow(x,win);
        XFlush(x);
        clipboard->leave();
    }

    bool line(std::string &out) {
        size_t from=begin;
        while(true){
            auto found=static_cast<char*>(memchr(data.data()+from,'\n',end-from));
            if(found){
                size_t at=found-data.data();
                out.assign(data.data()+begin,at-begin);
                begin=at+1;
                break;
            }
            size_t scanned=end-begin;
            need(scanned<(1u<<20),"command line too long");
            if(!fill())return false;
            from=begin+scanned;
        }
        payload.clear();
        auto mark=out.rfind(" #");
        if(mark==std::string::npos)return true;
        size_t size=std::stoul(out.substr(mark+2));
        need(size<=(256u<<20),"payload too large");
        while(end-begin<size)if(!fill())return false;
        payload.assign(data.data()+begin,data.data()+begin+size);
        begin+=size;
        received+=size;
        return true;
    }
    void frame() {
        if(!shown){shown=true;XStoreName(x,win,title.c_str());}
        // Say when the game stalls, and how much data the late frame brought.
        auto now=std::chrono::steady_clock::now();
        auto gap=std::chrono::duration_cast<std::chrono::milliseconds>(now-last).count();
        if(gap>=250)std::cerr<<"stall at "<<std::time(nullptr)<<": "<<gap<<" ms, "<<(received>>10)<<" KiB\n";
        last=now;
        received=0;
        events();
        tellSize();
        show();
        if(wantShot){wantShot=0;shot();}
    }
};
