// Tests the live window's clipboard. This program plays everyone else: the app
// behind the pipes, the user, another program, and a clipboard manager.
// Usage: clipboard-test VIEWER DIR, on an X screen of its own.
#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <chrono>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <fcntl.h>
#include <functional>
#include <iostream>
#include <signal.h>
#include <string>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>
using std::string;
using Clock=std::chrono::steady_clock;

static Display *x;
static Atom clipboard,utf8,targets,manager,keep,here;
static void check(bool ok,const string &what) {
    if(ok)return;
    std::cerr<<"FAILED: "<<what<<'\n';
    std::exit(1);
}
static bool until(const std::function<bool()> &done,int ms=5000) {
    for(auto end=Clock::now()+std::chrono::milliseconds(ms);Clock::now()<end;usleep(5000))if(done())return true;
    return false;
}
/// Another window's events, one kind at a time.
static bool event(Window win,int type,XEvent &e,int ms=5000) { return until([&]{return XCheckTypedWindowEvent(x,win,type,&e);},ms); }
static Window window() { return XCreateSimpleWindow(x,DefaultRootWindow(x),0,0,1,1,0,0,0); }
static Time now(Window win) {
    XSelectInput(x,win,PropertyChangeMask);
    XChangeProperty(x,win,here,XA_STRING,8,PropModeAppend,nullptr,0);
    XEvent e;
    check(event(win,PropertyNotify,e),"no time from the X server");
    return e.xproperty.time;
}
/// What the clipboard gives a program that asks; "" for nothing.
static string pasted(Window win) {
    XConvertSelection(x,clipboard,utf8,here,win,CurrentTime);
    XEvent e;
    check(event(win,SelectionNotify,e),"nobody answers for the clipboard");
    if(!e.xselection.property)return "";
    Atom type;int format;unsigned long count,left;unsigned char *bytes;
    XGetWindowProperty(x,win,here,0,1<<16,True,AnyPropertyType,&type,&format,&count,&left,&bytes);
    string text(reinterpret_cast<char*>(bytes),count*(format/8));
    XFree(bytes);
    return text;
}
/// Own a selection, and answer one request for it.
static void own(Window win,Atom selection) { XSetSelectionOwner(x,selection,win,now(win)); check(XGetSelectionOwner(x,selection)==win,"cannot own a selection"); }
static void reply(const XSelectionRequestEvent &r,bool ok) {
    XSelectionEvent a{};
    a.type=SelectionNotify;a.requestor=r.requestor;a.selection=r.selection;a.target=r.target;a.time=r.time;a.property=ok?r.property:None;
    XSendEvent(x,r.requestor,False,0,reinterpret_cast<XEvent*>(&a));
    XFlush(x);
}

struct Viewer {
    string dir;
    pid_t pid;
    int gl,questions,answers;
    Window win=0,other=window();
    uint32_t serial=0;

    Viewer(const char *program,const string &where):dir(where) {
        check(!system(("rm -rf '"+dir+"' && mkdir -p '"+dir+"'").c_str()),"no folder");
        for(const char *name:{"/gl","/gl-answer","/input","/clipboard","/clipboard-answer"})check(!mkfifo((dir+name).c_str(),0600),"no pipe");
        gl=open((dir+"/gl").c_str(),O_RDWR|O_CLOEXEC);
        questions=open((dir+"/clipboard").c_str(),O_RDWR|O_CLOEXEC);
        answers=open((dir+"/clipboard-answer").c_str(),O_RDWR|O_NONBLOCK|O_CLOEXEC);
        pid=fork();
        if(!pid){
            int log=open((dir+"/log").c_str(),O_WRONLY|O_CREAT,0600);
            dup2(log,1);dup2(log,2);
            execl(program,program,"--live",dir.c_str(),"clipboard test","64","64",nullptr);
            _exit(127);
        }
        check(until([&]{return (win=find());},20000),"the window does not open; see "+dir+"/log");
        // It draws before it looks at the pipes, so an answer means it is ready.
        ask();
        check(answer()=="","text without anybody using the window");
    }
    ~Viewer() { if(pid){kill(pid,SIGKILL);waitpid(pid,nullptr,0);} for(int fd:{gl,questions,answers})close(fd); XDestroyWindow(x,other); }
    static Window find() {
        Window root,parent,*all,found=0;
        unsigned count=0;
        XQueryTree(x,DefaultRootWindow(x),&root,&parent,&all,&count);
        for(unsigned i=0;i<count;i++){char *name=nullptr;if(XFetchName(x,all[i],&name)&&name){if(strstr(name,"clipboard test"))found=all[i];XFree(name);}}
        if(all)XFree(all);
        return found;
    }
    /// The user presses a key in the window.
    void use() {
        XEvent e{};
        e.xkey.type=KeyPress;e.xkey.display=x;e.xkey.window=win;e.xkey.root=DefaultRootWindow(x);e.xkey.time=now(other);e.xkey.keycode=XKeysymToKeycode(x,XK_Shift_L);
        XSendEvent(x,win,True,KeyPressMask,&e);
        XSync(x,False);
    }
    void record(uint32_t size,const string &text) {
        uint32_t header[]={++serial,size};
        string all(reinterpret_cast<char*>(header),8);
        all+=text;
        check(write(questions,all.data(),all.size())==ssize_t(all.size()),"full pipe");
    }
    void copy(const string &text) { record(uint32_t(text.size()),text); }
    void ask() { record(UINT32_MAX,""); }
    string answer() {
        uint32_t header[2];
        check(until([&]{return read(answers,header,8)==8;}),"the app gets no answer");
        check(header[0]==serial,"an answer to something else");
        string text(header[1],0);
        check(!header[1]||read(answers,text.data(),text.size())==ssize_t(text.size()),"half an answer");
        return text;
    }
    /// Used, and then copied, as by a button of the app.
    void copied(const string &text) { use();copy(text);check(until([&]{return XGetSelectionOwner(x,clipboard)==win;}),"the app cannot copy"); }
    void close_window() {
        XEvent e{};
        e.xclient.type=ClientMessage;e.xclient.window=win;e.xclient.message_type=XInternAtom(x,"WM_PROTOCOLS",False);e.xclient.format=32;
        e.xclient.data.l[0]=long(XInternAtom(x,"WM_DELETE_WINDOW",False));
        XSendEvent(x,win,False,0,&e);
        XFlush(x);
    }
    /// How long it still ran, in milliseconds.
    long ended() {
        int status=0;
        auto start=Clock::now();
        check(until([&]{return waitpid(pid,&status,WNOHANG)==pid;}),"the window does not close");
        pid=0;
        check(WIFEXITED(status)&&!WEXITSTATUS(status),"the window did not end well");
        return std::chrono::duration_cast<std::chrono::milliseconds>(Clock::now()-start).count();
    }
};

/// A clipboard manager takes the text of a window that closes.
static void managed(Viewer &viewer,const string &text) {
    Window win=window();
    own(win,manager);
    XEvent e;
    viewer.copied(text);
    viewer.close_window();
    check(event(win,SelectionRequest,e),"the clipboard manager is not asked");
    check(e.xselectionrequest.selection==manager&&e.xselectionrequest.target==keep,"the clipboard manager is asked for something else");
    check(pasted(win)==text,"the clipboard manager gets another text");
    reply(e.xselectionrequest,true);
    check(viewer.ended()<900,"it waits although the text is safe");
    check(!access((viewer.dir+"/closed").c_str(),F_OK),"nobody hears that the user closed the window");
    XDestroyWindow(x,win);
    XSync(x,False);
}

int main(int argc,char **argv) {
    check(argc==3,"usage: clipboard-test VIEWER DIR");
    x=XOpenDisplay(nullptr);
    check(x,"no X display");
    auto atom=[](const char *name){return XInternAtom(x,name,False);};
    clipboard=atom("CLIPBOARD");utf8=atom("UTF8_STRING");targets=atom("TARGETS");manager=atom("CLIPBOARD_MANAGER");keep=atom("SAVE_TARGETS");here=atom("TEST");
    const string text="ABCDEF é 名";
    auto start=[&]{return Viewer(argv[1],argv[2]);};
    {
        auto v=start();
        v.copy(text);
        v.ask();
        check(v.answer()=="","an unused window gives text");
        check(XGetSelectionOwner(x,clipboard)==None,"an unused window can copy");
        v.copied(text);
        check(pasted(v.other)==text,"another program gets another text");
        v.ask();
        check(v.answer()==text,"the app does not get its own text back");
        // Another program copies something now.
        own(v.other,clipboard);
        v.use();
        v.ask();
        XEvent e;
        check(event(v.other,SelectionRequest,e),"the app cannot paste");
        XChangeProperty(x,e.xselectionrequest.requestor,e.xselectionrequest.property,utf8,8,PropModeReplace,reinterpret_cast<const unsigned char*>("theirs"),6);
        reply(e.xselectionrequest,true);
        check(v.answer()=="theirs","the app pastes another text");
    }
    std::cout<<"copy and paste ok\n";
    { auto v=start();managed(v,text); }
    std::cout<<"kept after closing ok\n";
    {
        auto v=start();
        Window win=window();
        own(win,manager);
        v.copied(text);
        // The app ends by itself: the other end of its pipe closes.
        close(v.gl);
        v.gl=-1;
        XEvent e;
        check(event(win,SelectionRequest,e),"the clipboard manager is not asked when the app ends");
        check(pasted(win)==text,"the text of an app that ended is lost");
        reply(e.xselectionrequest,true);
        check(v.ended()<900,"it waits although the text is safe");
        XDestroyWindow(x,win);
        XSync(x,False);
    }
    std::cout<<"kept after the app ends ok\n";
    {
        auto v=start();
        Window win=window();
        own(win,manager);
        v.copied(text);
        v.close_window();
        check(v.ended()<2000,"a silent clipboard manager keeps the window from closing");
        XDestroyWindow(x,win);
        XSync(x,False);
    }
    { auto v=start();v.copied(text);v.close_window();check(v.ended()<900,"it waits for a clipboard manager that is not there"); }
    std::cout<<"closing never hangs ok\n";
}
