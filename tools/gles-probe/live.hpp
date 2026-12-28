// Live window for replay.cpp: reads GL commands from DIR/gl as a guest issues
// them, shows each finished frame and writes pointer records to DIR/input.
#pragma once
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES3/gl3.h>
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <algorithm>
#include <csignal>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fcntl.h>
#include <iostream>
#include <poll.h>
#include <stdexcept>
#include <string>
#include <unistd.h>
#include <vector>

class Live {
    static inline volatile std::sig_atomic_t wantShot=0;
    std::string dir,title;
    int width,height,outWidth,outHeight;
    int commands=-1,input=-1;
    Display *x=nullptr;
    Window win=0;
    Atom closing=0;
    EGLDisplay egl=nullptr;
    EGLSurface surface=nullptr;
    GLuint screenBuffer=0;
    std::vector<char> data=std::vector<char>(1<<22);
    size_t begin=0,end=0;
    bool pressed=false,shown=false;

    static void need(bool ok,const char *what){if(!ok)throw std::runtime_error(what);}

    struct Area {int x,y,w,h;};
    Area area() const {
        double scale=std::min(double(outWidth)/width,double(outHeight)/height);
        int w=std::max(1,int(width*scale)),h=std::max(1,int(height*scale));
        return {(outWidth-w)/2,(outHeight-h)/2,w,h};
    }
    void send(int action,int px,int py) const {
        auto a=area();
        struct {int32_t action;float x,y;} record={action,
            std::clamp((px-a.x)*float(width)/a.w,0.f,float(width-1)),
            std::clamp((py-a.y)*float(height)/a.h,0.f,float(height-1))};
        static_assert(sizeof record==12);
        if(write(input,&record,sizeof record)<0)return; // Full: drop this event.
    }
    void events() {
        bool moved=false;
        int mx=0,my=0;
        while(XPending(x)){
            XEvent e;
            XNextEvent(x,&e);
            if(e.type==ClientMessage&&Atom(e.xclient.data.l[0])==closing)std::exit(0);
            if(e.type==ConfigureNotify){outWidth=std::max(1,e.xconfigure.width);outHeight=std::max(1,e.xconfigure.height);}
            if(e.type==Expose&&shown)show();
            if(e.type==MotionNotify&&pressed){moved=true;mx=e.xmotion.x;my=e.xmotion.y;}
            if(e.type==ButtonPress&&e.xbutton.button==1&&!pressed){
                auto a=area();
                int dx=e.xbutton.x-a.x,dy=e.xbutton.y-a.y;
                if(dx>=0&&dy>=0&&dx<a.w&&dy<a.h){pressed=true;send(0,e.xbutton.x,e.xbutton.y);}
            }
            if(e.type==ButtonRelease&&e.xbutton.button==1&&pressed){
                if(moved){send(2,mx,my);moved=false;}
                pressed=false;
                send(1,e.xbutton.x,e.xbutton.y);
            }
        }
        if(moved)send(2,mx,my);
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
        glBindFramebuffer(GL_READ_FRAMEBUFFER,screenBuffer);
        glBindFramebuffer(GL_DRAW_FRAMEBUFFER,0);
        glClear(GL_COLOR_BUFFER_BIT);
        auto a=area();
        glBlitFramebuffer(0,0,width,height,a.x,outHeight-a.y-a.h,a.x+a.w,outHeight-a.y,GL_COLOR_BUFFER_BIT,GL_LINEAR);
        eglSwapBuffers(egl,surface);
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
            pollfd fds[]={{commands,POLLIN,0},{ConnectionNumber(x),POLLIN,0}};
            if(poll(fds,2,-1)<0){if(errno==EINTR)continue;return false;}
            if(fds[1].revents&(POLLERR|POLLHUP))return false;
            if(fds[0].revents&POLLIN){
                ssize_t n=read(commands,data.data()+end,data.size()-end);
                if(n>0){end+=n;return true;}
                if(n==0)return false;
            } else if(fds[0].revents&(POLLHUP|POLLERR))return false;
        }
    }
public:
    std::vector<unsigned char> payload;

    Live(std::string where,std::string name,int w,int h):dir(where),title(name),width(w),height(h),outWidth(w),outHeight(h) {
        commands=open((dir+"/gl").c_str(),O_RDONLY|O_NONBLOCK|O_CLOEXEC);
        input=open((dir+"/input").c_str(),O_RDWR|O_NONBLOCK|O_CLOEXEC);
        need(commands>=0&&input>=0,"missing gl or input pipe");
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
        XSelectInput(x,win,ExposureMask|StructureNotifyMask|ButtonPressMask|ButtonReleaseMask|PointerMotionMask);
        closing=XInternAtom(x,"WM_DELETE_WINDOW",False);
        XSetWMProtocols(x,win,&closing,1);
        XClassHint hint{const_cast<char*>("droidbridge"),const_cast<char*>("DroidBridge")};
        XSetClassHint(x,win,&hint);
        XStoreName(x,win,(title+" - loading...").c_str());
        if(!getenv("DDB_HIDDEN"))XMapWindow(x,win);
        surface=eglCreateWindowSurface(egl,config,win,nullptr);
        EGLint version[]={EGL_CONTEXT_CLIENT_VERSION,3,EGL_NONE};
        auto context=eglCreateContext(egl,config,EGL_NO_CONTEXT,version);
        need(surface&&context&&eglMakeCurrent(egl,surface,surface,context),"eglMakeCurrent failed");
        // Presenting never blocks, so frames cannot pile up in the pipe.
        eglSwapInterval(egl,0);
        std::cerr<<glGetString(GL_RENDERER)<<" "<<glGetString(GL_VERSION)<<'\n';
        GLuint color,depth;
        glGenTextures(1,&color);
        glBindTexture(GL_TEXTURE_2D,color);
        glTexStorage2D(GL_TEXTURE_2D,1,GL_RGBA8,w,h);
        glBindTexture(GL_TEXTURE_2D,0);
        glGenRenderbuffers(1,&depth);
        glBindRenderbuffer(GL_RENDERBUFFER,depth);
        glRenderbufferStorage(GL_RENDERBUFFER,GL_DEPTH24_STENCIL8,w,h);
        glBindRenderbuffer(GL_RENDERBUFFER,0);
        glGenFramebuffers(1,&screenBuffer);
        glBindFramebuffer(GL_FRAMEBUFFER,screenBuffer);
        glFramebufferTexture2D(GL_FRAMEBUFFER,GL_COLOR_ATTACHMENT0,GL_TEXTURE_2D,color,0);
        glFramebufferRenderbuffer(GL_FRAMEBUFFER,GL_DEPTH_STENCIL_ATTACHMENT,GL_RENDERBUFFER,depth);
        need(glCheckFramebufferStatus(GL_FRAMEBUFFER)==GL_FRAMEBUFFER_COMPLETE,"screen buffer incomplete");
        glViewport(0,0,w,h);
        glClear(GL_COLOR_BUFFER_BIT);
        show();
    }
    /// The guest's default framebuffer.
    GLuint screen() const {return screenBuffer;}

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
        return true;
    }
    void frame() {
        if(!shown){shown=true;XStoreName(x,win,title.c_str());}
        events();
        show();
        if(wantShot){wantShot=0;shot();}
    }
};
