// The desktop's clipboard for the app in the live window. The app asks through
// DIR/clipboard and is answered through DIR/clipboard-answer. It is not trusted,
// so it gets nothing, and changes nothing, unless the user has just used it.
#pragma once
#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <chrono>
#include <cstdint>
#include <cstring>
#include <fcntl.h>
#include <iostream>
#include <poll.h>
#include <string>
#include <sys/ioctl.h>
#include <unistd.h>

class Clipboard {
    /// Bytes of UTF-8. With its header it fits into an empty pipe.
    static constexpr size_t longest=1<<15;
    static constexpr uint32_t read_=UINT32_MAX;
    struct Header {uint32_t serial,size;}; // From the app, `read_` instead of a size asks for the text.
    static_assert(sizeof(Header)==8);
    Display *x;
    Window win;
    int questions,answers;
    Atom clipboard,utf8,plain,targets,timestamp,here,manager,keep;
    std::string own,incoming;
    bool owner=false,waiting=false;
    uint32_t asked=0;
    Time event=CurrentTime,since=CurrentTime;
    std::chrono::steady_clock::time_point last{};

    bool allowed() const {return event!=CurrentTime&&std::chrono::steady_clock::now()-last<std::chrono::seconds(5);}
    void answer(const std::string &text) {
        waiting=false;
        // Something is left if the app stopped waiting; it removes that first.
        int left=0;
        if(ioctl(answers,FIONREAD,&left)||left||text.size()>longest)return;
        Header header{asked,uint32_t(text.size())};
        std::string all(reinterpret_cast<char*>(&header),sizeof header);
        all+=text;
        if(write(answers,all.data(),all.size())<0)return;
    }
    void copy(std::string text) {
        if(!allowed())return;
        own=std::move(text);
        since=event;
        XSetSelectionOwner(x,clipboard,win,since);
        owner=XGetSelectionOwner(x,clipboard)==win;
    }
    void paste() {
        if(!allowed())return answer("");
        if(owner)return answer(own);
        XConvertSelection(x,clipboard,utf8,here,win,event);
        waiting=true;
    }
    /// Another program wants the text that the app has copied.
    void give(const XSelectionRequestEvent &e) {
        XSelectionEvent reply{};
        reply.type=SelectionNotify;
        reply.requestor=e.requestor;
        reply.selection=e.selection;
        reply.target=e.target;
        reply.time=e.time;
        Atom to=e.property?e.property:e.target;
        if(owner&&e.selection==clipboard){
            reply.property=to;
            auto bytes=reinterpret_cast<const unsigned char*>(own.data());
            if(e.target==targets){
                Atom all[]={targets,timestamp,utf8,plain};
                XChangeProperty(x,e.requestor,to,XA_ATOM,32,PropModeReplace,reinterpret_cast<unsigned char*>(all),4);
            } else if(e.target==timestamp)XChangeProperty(x,e.requestor,to,XA_INTEGER,32,PropModeReplace,reinterpret_cast<unsigned char*>(&since),1);
            else if(e.target==utf8||e.target==plain)XChangeProperty(x,e.requestor,to,e.target,8,PropModeReplace,bytes,int(own.size()));
            else reply.property=None;
        }
        XSendEvent(x,e.requestor,False,0,reinterpret_cast<XEvent*>(&reply));
        XFlush(x);
    }
    void take(const XSelectionEvent &e) {
        std::string text;
        if(e.property){
            Atom type=None;
            int format=0;
            unsigned long count=0,left=0;
            unsigned char *bytes=nullptr;
            // Longer texts, and those that come in pieces, are left out.
            if(XGetWindowProperty(x,win,here,0,longest/4,True,utf8,&type,&format,&count,&left,&bytes)==Success){
                if(type==utf8&&format==8&&!left)text.assign(reinterpret_cast<char*>(bytes),count);
                if(bytes)XFree(bytes);
            }
            XDeleteProperty(x,win,here);
        }
        if(waiting)answer(text);
    }
    /// The requestor's window may be gone; that must not end this program.
    static int ignore(Display*,XErrorEvent *e) {
        char text[128];
        XGetErrorText(e->display,e->error_code,text,sizeof text);
        std::cerr<<"X: "<<text<<" (request "<<int(e->request_code)<<")\n";
        return 0;
    }
public:
    Clipboard(const std::string &dir,Display *display,Window window):x(display),win(window) {
        questions=open((dir+"/clipboard").c_str(),O_RDWR|O_NONBLOCK|O_CLOEXEC);
        answers=open((dir+"/clipboard-answer").c_str(),O_RDWR|O_NONBLOCK|O_CLOEXEC);
        auto atom=[&](const char *name){return XInternAtom(x,name,False);};
        clipboard=atom("CLIPBOARD");utf8=atom("UTF8_STRING");plain=atom("text/plain;charset=utf-8");
        targets=atom("TARGETS");timestamp=atom("TIMESTAMP");here=atom("DDB_CLIPBOARD");
        manager=atom("CLIPBOARD_MANAGER");keep=atom("SAVE_TARGETS");
        XSetErrorHandler(ignore);
    }
    /// To wait for the app; negative if there is no such pipe.
    int descriptor() const {return questions;}
    /// Look at each event of the window.
    void see(const XEvent &e) {
        auto used=[&](Time time){event=time;last=std::chrono::steady_clock::now();};
        if(e.type==KeyPress)used(e.xkey.time);
        if((e.type==ButtonPress||e.type==ButtonRelease)&&e.xbutton.button==Button1)used(e.xbutton.time);
        if(e.type==FocusOut&&e.xfocus.mode==NotifyNormal)event=CurrentTime;
        if(e.type==SelectionRequest)give(e.xselectionrequest);
        if(e.type==SelectionNotify)take(e.xselection);
        if(e.type==SelectionClear&&e.xselectionclear.selection==clipboard){owner=false;own.clear();}
    }
    /// Before the window closes: what the app copied would go with it, so hand it
    /// to the desktop's clipboard manager. Some desktops need no such request.
    void leave() {
        if(!owner||XGetSelectionOwner(x,manager)==None)return;
        XDeleteProperty(x,win,here); // Without a list, it takes every format.
        XConvertSelection(x,manager,keep,here,win,since);
        auto end=std::chrono::steady_clock::now()+std::chrono::seconds(1);
        while(true){
            XEvent e;
            while(XPending(x)){
                XNextEvent(x,&e);
                if(e.type==SelectionRequest)give(e.xselectionrequest);
                if(e.type==SelectionNotify&&e.xselection.selection==manager)return;
                if(e.type==SelectionClear&&e.xselectionclear.selection==clipboard)return;
            }
            auto left=std::chrono::duration_cast<std::chrono::milliseconds>(end-std::chrono::steady_clock::now()).count();
            pollfd wait{ConnectionNumber(x),POLLIN,0};
            if(left<=0||poll(&wait,1,int(left))<=0||wait.revents&(POLLERR|POLLHUP))return;
        }
    }
    /// Do what the app has asked for.
    void work() {
        char some[4096];
        for(ssize_t n;questions>=0&&(n=read(questions,some,sizeof some))>0;)incoming.append(some,n);
        while(incoming.size()>=sizeof(Header)){
            Header header;
            memcpy(&header,incoming.data(),sizeof header);
            if(header.size==read_){
                incoming.erase(0,sizeof header);
                asked=header.serial;
                paste();
                continue;
            }
            if(header.size>longest){close(questions);questions=-1;incoming.clear();return;} // Not what our side sends.
            if(incoming.size()<sizeof header+header.size)return;
            std::string text=incoming.substr(sizeof header,header.size);
            incoming.erase(0,sizeof header+header.size);
            copy(std::move(text));
        }
        XFlush(x);
    }
};
