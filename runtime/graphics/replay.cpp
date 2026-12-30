// Offline diagnostic for trusted local DGL captures only. Run in an isolated
// software renderer with a time limit. No commands are accepted from the network.
// --live instead shows a running guest in a window; see live.hpp.
// g++ -std=c++17 replay.cpp -lEGL -lGLESv2 -lX11 -o replay
#include "live.hpp"
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES3/gl3.h>
#include <algorithm>
#include <array>
#include <cstring>
#include <fstream>
#include <iostream>
#include <map>
#include <memory>
#include <sstream>
#include <stdexcept>
#include <vector>
using namespace std;
using Bytes = vector<unsigned char>;
using Names = map<GLuint,GLuint>;

static void check(bool ok, const string &error) {
    if (!ok) throw runtime_error(error);
}
static int bounded(long long n, int max) {
    check(n >= 0 && n <= max, "size out of bounds");
    return int(n);
}
static unique_ptr<Live> live;
static Bytes blob(const string &s) {
    if (s == "-") return {};
    if (live && s[0] == '#') return live->payload;
    check(s.size() % 2 && s[0] == 'x' && s.size() <= 134217729, "invalid blob");
    auto digit=[](char c) {
        if (c >= '0' && c <= '9') return c-'0';
        if (c >= 'a' && c <= 'f') return c-'a'+10;
        if (c >= 'A' && c <= 'F') return c-'A'+10;
        throw runtime_error("invalid hex");
    };
    Bytes b(s.size()/2);
    for(size_t i=0;i<b.size();i++) b[i]=digit(s[2*i+1])*16+digit(s[2*i+2]);
    return b;
}
static GLuint ref(const Names &names, GLuint n) {
    if (!n) return 0;
    check(names.count(n), "missing object " + to_string(n));
    return names.at(n);
}
/// How many bytes a picture of this size takes.
static size_t needed(int width,int height,int layers,GLenum format,GLenum type) {
    size_t each;
    switch(format){
        case GL_RED: case GL_ALPHA: case GL_LUMINANCE: each=1;break;
        case GL_RG: case GL_LUMINANCE_ALPHA: each=2;break;
        case GL_RGB: each=3;break;
        case GL_RGBA: each=4;break;
        default: throw runtime_error("unsupported texture format");
    }
    switch(type){
        case GL_UNSIGNED_BYTE:break;
        case GL_HALF_FLOAT:each*=2;break;
        case GL_FLOAT:each*=4;break;
        case GL_UNSIGNED_SHORT_5_6_5:
        case GL_UNSIGNED_SHORT_4_4_4_4:
        case GL_UNSIGNED_SHORT_5_5_5_1:each=2;break;
        default: throw runtime_error("unsupported texture type");
    }
    check(width>0 && height>0 && layers>0,"texture without a size has data");
    GLint alignment;
    glGetIntegerv(GL_UNPACK_ALIGNMENT,&alignment);
    size_t row=width*each,stride=(row+alignment-1)/alignment*alignment;
    return stride*(size_t(height)*layers-1)+row;
}
// Apps may keep depth and stencil in two buffers, as phones can. Desktop drivers
// refuse that, so each such buffer has room for both, and the one with the depth is used.
static GLenum together(GLenum format) {
    return format==GL_DEPTH_COMPONENT16||format==GL_DEPTH_COMPONENT24||format==GL_STENCIL_INDEX8?GL_DEPTH24_STENCIL8:format;
}
static GLuint attached(GLenum to,GLenum part) {
    GLint kind=0,name=0;
    glGetFramebufferAttachmentParameteriv(to,part,GL_FRAMEBUFFER_ATTACHMENT_OBJECT_TYPE,&kind);
    if(kind!=GL_RENDERBUFFER) return 0;
    glGetFramebufferAttachmentParameteriv(to,part,GL_FRAMEBUFFER_ATTACHMENT_OBJECT_NAME,&name);
    return name;
}
static void attach(GLenum to,GLenum part,GLenum kind,GLuint buffer) {
    GLuint depth=buffer && part==GL_STENCIL_ATTACHMENT?attached(to,GL_DEPTH_ATTACHMENT):0;
    glFramebufferRenderbuffer(to,part,kind,depth?depth:buffer);
    if(buffer && part==GL_DEPTH_ATTACHMENT && attached(to,GL_STENCIL_ATTACHMENT)) glFramebufferRenderbuffer(to,GL_STENCIL_ATTACHMENT,kind,buffer);
}
static void init(int w,int h) {
    setenv("LIBGL_ALWAYS_SOFTWARE","1",1);
    setenv("__EGL_VENDOR_LIBRARY_FILENAMES","/usr/share/glvnd/egl_vendor.d/50_mesa.json",1);
    auto d=eglGetPlatformDisplay(EGL_PLATFORM_SURFACELESS_MESA,EGL_DEFAULT_DISPLAY,nullptr);
    check(eglInitialize(d,nullptr,nullptr),"eglInitialize failed");
    EGLint attrs[]={EGL_SURFACE_TYPE,EGL_PBUFFER_BIT,EGL_RENDERABLE_TYPE,EGL_OPENGL_ES3_BIT,
        EGL_RED_SIZE,8,EGL_GREEN_SIZE,8,EGL_BLUE_SIZE,8,EGL_ALPHA_SIZE,8,
        EGL_DEPTH_SIZE,24,EGL_STENCIL_SIZE,8,EGL_NONE};
    EGLConfig config;
    EGLint count=0;
    check(eglChooseConfig(d,attrs,&config,1,&count)&&count,"missing EGL config");
    EGLint dimensions[]={EGL_WIDTH,w,EGL_HEIGHT,h,EGL_NONE};
    auto surface=eglCreatePbufferSurface(d,config,dimensions);
    EGLint version[]={EGL_CONTEXT_CLIENT_VERSION,3,EGL_NONE};
    auto context=eglCreateContext(d,config,EGL_NO_CONTEXT,version);
    check(context && surface && eglMakeCurrent(d,surface,surface,context),"eglMakeCurrent failed");
    cerr<<glGetString(GL_RENDERER)<<" "<<glGetString(GL_VERSION)<<'\n';
}
static int lineNo;
int main(int argc,char **argv) try {
    const bool window=argc==6&&string(argv[1])=="--live";
    check(argc==3||argc==5||argc==6,"usage: replay LOG OUT.ppm [width height [draw_number]] | replay --live DIR TITLE width height");
    int w=window?bounded(stoi(argv[4]),4096):argc>=5?bounded(stoi(argv[3]),4096):64;
    int h=window?bounded(stoi(argv[5]),4096):argc>=5?bounded(stoi(argv[4]),4096):64;
    int stop=argc==6&&!window?bounded(stoi(argv[5]),100000):0;
    ifstream in;
    if(!window) in.open(argv[1]);
    check(in.good()&&w&&h,"invalid input or dimensions");
    if(window) live=make_unique<Live>(argv[2],argv[3],w,h);
    else init(w,h);
    // A live guest's window is an off-screen buffer that Live scales and shows.
    auto target=[&](Names &names,GLuint id){return !id&&live?live->screen():ref(names,id);};
    Names shader,program,buffer,vao,texture,framebuffer,renderbuffer;
    GLuint current=0;
    map<pair<GLuint,GLint>,GLint> uniform;
    auto location=[&](GLint guest){
        if(guest==-1||live) return guest; // A live guest knows the real ones.
        check(uniform.count({current,guest}),"unknown uniform location");
        return uniform.at({current,guest});
    };
    map<string,int> ignored;
    string line;
    int draws=0,errors=0,peak=0,peakDraw=0;
    Bytes pixels;
    size_t total=0;
    while(live?live->line(line):bool(getline(in,line))) try {
        ++lineNo;
        if(live && line=="DGL swap") {
            live->frame();
            if(auto err=glGetError(); err && ++errors<=16) cerr<<"frame GL error 0x"<<hex<<err<<dec<<'\n';
            continue;
        }
        if(int w=0,h=0; live && sscanf(line.c_str(),"DGL size %d %d",&w,&h)==2) { live->resize(w,h); continue; }
        total+=line.size();
        check(live || (total<=2048ull*1024*1024 && line.size()<130u*1024*1024),"capture too large");
        if(line.compare(0,4,"DGL ")) continue;
        istringstream fields(line.substr(4));
        string op,word;
        fields>>op;
        vector<string> a;
        while(fields>>word) a.push_back(word);
        auto n=[&](int i){return stoll(a.at(i));};
        auto f=[&](int i){return stof(a.at(i));};
        auto gen=[&](Names &names,auto func){
            int k=bounded(n(0),4096);
            auto ids=blob(a.at(1));
            check(ids.size()==4u*k,"bad object ids");
            vector<GLuint> real(k);
            func(k,real.data());
            for(int i=0;i<k;i++){
                GLuint id;
                memcpy(&id,&ids[i*4],4);
                names[id]=real[i];
            }
        };
        auto drop=[&](Names &names,auto func){
            int k=bounded(n(0),4096);
            auto ids=blob(a.at(1));
            check(ids.size()==4u*k,"bad object ids");
            for(int i=0;i<k;i++){
                GLuint id;
                memcpy(&id,&ids[i*4],4);
                auto entry=names.find(id);
                if(!id||entry==names.end()) continue;
                func(1,&entry->second);
                names.erase(entry);
            }
        };
        bool draw=false;
        if(op=="glGenTextures") gen(texture,glGenTextures);
        else if(op=="glGenFramebuffers") gen(framebuffer,glGenFramebuffers);
        else if(op=="glGenRenderbuffers") gen(renderbuffer,glGenRenderbuffers);
        else if(op=="glBindFramebuffer") glBindFramebuffer(n(0),target(framebuffer,n(1)));
        else if(op=="glDeleteTextures") drop(texture,glDeleteTextures);
        else if(op=="glDeleteBuffers") drop(buffer,glDeleteBuffers);
        else if(op=="glDeleteFramebuffers") {
            drop(framebuffer,glDeleteFramebuffers);
            // Deleting a bound framebuffer reverts to the window.
            if(live) for(auto [name,kind]:{pair{GL_DRAW_FRAMEBUFFER_BINDING,GL_DRAW_FRAMEBUFFER},{GL_READ_FRAMEBUFFER_BINDING,GL_READ_FRAMEBUFFER}}) {
                GLint bound;
                glGetIntegerv(name,&bound);
                if(!bound) glBindFramebuffer(kind,live->screen());
            }
        }
        else if(op=="glDeleteRenderbuffers") drop(renderbuffer,glDeleteRenderbuffers);
        else if(op=="glDeleteVertexArrays") drop(vao,glDeleteVertexArrays);
        else if(op=="glDeleteShader") {if(shader.count(n(0))) {glDeleteShader(shader[n(0)]);shader.erase(n(0));}}
        else if(op=="glDeleteProgram") {if(program.count(n(0))) {glDeleteProgram(program[n(0)]);program.erase(n(0));}}
        else if(op=="glPolygonOffset") glPolygonOffset(f(0),f(1));
        else if(op=="glTexParameterf") glTexParameterf(n(0),n(1),f(2));
        else if(op=="glBindRenderbuffer") glBindRenderbuffer(n(0),ref(renderbuffer,n(1)));
        else if(op=="glFramebufferTexture2D") glFramebufferTexture2D(n(0),n(1),n(2),ref(texture,n(3)),n(4));
        else if(op=="glFramebufferRenderbuffer") attach(n(0),n(1),n(2),ref(renderbuffer,n(3)));
        else if(op=="glRenderbufferStorage") glRenderbufferStorage(n(0),together(n(1)),bounded(n(2),4096),bounded(n(3),4096));
        else if(op=="glGenBuffers") gen(buffer,glGenBuffers);
        else if(op=="glGenVertexArrays") gen(vao,glGenVertexArrays);
        else if(op=="glCreateShader") shader[n(1)]=glCreateShader(n(0));
        else if(op=="glCreateProgram") program[n(0)]=glCreateProgram();
        else if(op=="glShaderSource") {
            auto b=blob(a.at(1));
            int len=bounded(b.size(),1<<20);
            auto text=reinterpret_cast<const char*>(b.data());
            glShaderSource(ref(shader,n(0)),1,&text,&len);
        } else if(op=="glCompileShader" || op=="glLinkProgram"){
            char log[4096]={};
            GLint ok=0;
            if(op=="glCompileShader"){
                auto id=ref(shader,n(0));
                glCompileShader(id);
                glGetShaderiv(id,GL_COMPILE_STATUS,&ok);
                glGetShaderInfoLog(id,sizeof(log),nullptr,log);
            } else {
                auto id=ref(program,n(0));
                glLinkProgram(id);
                glGetProgramiv(id,GL_LINK_STATUS,&ok);
                glGetProgramInfoLog(id,sizeof(log),nullptr,log);
                if(ok&&!live){
                    for(auto param:{GL_ACTIVE_ATTRIBUTES,GL_ACTIVE_UNIFORMS}){
                        GLint k;
                        glGetProgramiv(id,param,&k);
                        for(int i=0;i<k;i++){
                            char name[256]={};
                            GLint size;
                            GLenum type;
                            bool attr=param==GL_ACTIVE_ATTRIBUTES;
                            if(attr) glGetActiveAttrib(id,i,256,nullptr,&size,&type,name);
                            else glGetActiveUniform(id,i,256,nullptr,&size,&type,name);
                            cerr<<(attr?"attribute ":"uniform ")<<name<<" location "<<
                                (attr?glGetAttribLocation(id,name):glGetUniformLocation(id,name))<<'\n';
                        }
                    }
                }
            }
            check(ok,string(op)+" failed: "+log);
        } else if(op=="ask"&&live){
            const string what=a.at(0);
            string answer;
            if(what=="program"){
                auto id=program.count(n(1))?program[n(1)]:0;
                GLint ok=0;
                if(id) glGetProgramiv(id,GL_LINK_STATUS,&ok);
                answer=to_string(ok)+"\n";
                for(auto param:{GL_ACTIVE_ATTRIBUTES,GL_ACTIVE_UNIFORMS}){
                    GLint k=0;
                    if(ok) glGetProgramiv(id,param,&k);
                    for(int i=0;i<k;i++){
                        char name[1024]={};
                        GLint size=0;
                        GLenum type=0;
                        bool attr=param==GL_ACTIVE_ATTRIBUTES;
                        if(attr) glGetActiveAttrib(id,i,sizeof name,nullptr,&size,&type,name);
                        else glGetActiveUniform(id,i,sizeof name,nullptr,&size,&type,name);
                        GLint where=attr?glGetAttribLocation(id,name):glGetUniformLocation(id,name);
                        // Uniform blocks are not passed on.
                        if(where<0&&!attr) continue;
                        answer+=string(attr?"a ":"u ")+to_string(where)+' '+to_string(type)+' '+to_string(size)+' '+name+'\n';
                    }
                }
                char log[4096]={};
                if(id) glGetProgramInfoLog(id,sizeof(log),nullptr,log);
                answer+=string("\n")+log;
            } else if(what=="framebuffer") answer=to_string(glCheckFramebufferStatus(n(1)));
            else if(what=="pixels"){
                int width=bounded(n(3),4096),height=bounded(n(4),4096);
                answer.resize(size_t(width)*height*16);
                GLsizei written=0;
                GLint alignment;
                glGetIntegerv(GL_PACK_ALIGNMENT,&alignment);
                glPixelStorei(GL_PACK_ALIGNMENT,1);
                while(glGetError());
                glReadPixels(n(1),n(2),width,height,n(5),n(6),answer.data());
                glPixelStorei(GL_PACK_ALIGNMENT,alignment);
                int channels=n(5)==GL_RGBA?4:n(5)==GL_RGB?3:n(5)==GL_RG?2:1;
                int each=n(6)==GL_FLOAT?4*channels:n(6)==GL_HALF_FLOAT?2*channels:n(6)==GL_UNSIGNED_BYTE?channels:2;
                if(!glGetError()) written=width*height*each;
                answer.resize(written);
            } else if(what=="integer"){
                GLint values[4]={};
                glGetIntegerv(n(1),values);
                while(glGetError());
                for(auto value:values) answer+=to_string(value)+' ';
            }
            live->answer(answer);
        } else if(op=="glBindAttribLocation"){
            auto b=blob(a.at(2)); b.push_back(0);
            glBindAttribLocation(ref(program,n(0)),n(1),reinterpret_cast<char*>(b.data()));
        } else if(op=="glAttachShader") glAttachShader(ref(program,n(0)),ref(shader,n(1)));
        else if(op=="glUseProgram") {current=n(0);glUseProgram(ref(program,current));}
        else if(op=="glGetUniformLocation"){
            auto name=blob(a.at(1)); name.push_back(0);
            uniform[{n(0),n(2)}]=glGetUniformLocation(ref(program,n(0)),reinterpret_cast<char*>(name.data()));
        } else if(op=="glUniform1i") glUniform1i(location(n(0)),n(1));
        else if(op=="glUniform4fv"||op=="glUniform3fv"||op=="glUniform2fv"||op=="glUniform1fv"){
            int components=op[9]-'0';
            int count=bounded(n(1),4096);
            auto b=blob(a.at(2));
            check(b.size()==4u*components*count,"uniform size mismatch");
            vector<float> values(count*components);
            if(count) memcpy(values.data(),b.data(),b.size());
            const auto upload=std::array{glUniform1fv,glUniform2fv,glUniform3fv,glUniform4fv};
            upload.at(components-1)(location(n(0)),count,values.data());
        }
        else if(op=="glBindBuffer") glBindBuffer(n(0),ref(buffer,n(1)));
        else if(op=="glBindVertexArray") glBindVertexArray(ref(vao,n(0)));
        else if(op=="glBindTexture") glBindTexture(n(0),ref(texture,n(1)));
        else if(op=="glBufferData" || op=="glBufferSubData"){
            bool sub=op=="glBufferSubData";
            int len=bounded(n(sub?2:1),32<<20);
            auto b=blob(a.at(sub?3:2));
            check(b.size()==size_t(len)||(!sub&&b.empty()),"bad buffer size");
            if(sub) glBufferSubData(n(0),bounded(n(1),32<<20),len,b.data());
            else glBufferData(n(0),len,b.empty()?nullptr:b.data(),n(3));
        } else if(op=="glCompressedTexSubImage2D"){
            int width=bounded(n(4),4096),height=bounded(n(5),4096);
            int size=bounded(n(7),32<<20);
            auto bytes=blob(a.at(8));
            check(bytes.size()==size_t(size),"bad compressed texture size");
            glCompressedTexSubImage2D(n(0),n(1),n(2),n(3),width,height,n(6),size,bytes.data());
        } else if(op=="glTexImage2D"||op=="glTexSubImage2D"||op=="glTexImage3D"||op=="glTexSubImage3D"){
            bool sub=op=="glTexSubImage2D"||op=="glTexSubImage3D",flat=op[op.size()-2]=='2';
            // The size, and after it the format, the type and the pixels.
            int at=flat?(sub?4:3):(sub?5:3),format=flat?6:sub?8:7;
            int width=bounded(n(at),4096),height=bounded(n(at+1),4096),layers=flat?1:bounded(n(at+2),2048);
            auto b=blob(a.at(format+2));
            check(!sub || !b.empty() || !width || !height || !layers,"missing texture data");
            if(!b.empty()) check(b.size()>=needed(width,height,layers,n(format),n(format+1)),"texture upload truncated");
            auto from=b.empty()?nullptr:b.data();
            if(op=="glTexSubImage2D") glTexSubImage2D(n(0),n(1),n(2),n(3),width,height,n(6),n(7),from);
            else if(op=="glTexImage2D") glTexImage2D(n(0),n(1),n(2),width,height,n(5),n(6),n(7),from);
            else if(sub) glTexSubImage3D(n(0),n(1),n(2),n(3),n(4),width,height,layers,n(8),n(9),from);
            else glTexImage3D(n(0),n(1),n(2),width,height,layers,n(6),n(7),n(8),from);
        } else if(op=="glTexStorage3D") glTexStorage3D(n(0),n(1),n(2),bounded(n(3),4096),bounded(n(4),4096),bounded(n(5),2048));
        else if(op=="glCompressedTexImage3D"||op=="glCompressedTexSubImage3D"){
            bool sub=op=="glCompressedTexSubImage3D";
            int at=sub?5:3,size=bounded(n(sub?9:7),256<<20);
            int width=bounded(n(at),4096),height=bounded(n(at+1),4096),layers=bounded(n(at+2),2048);
            auto b=blob(a.at(sub?10:8));
            check(b.size()==size_t(size),"bad compressed texture size");
            if(sub) glCompressedTexSubImage3D(n(0),n(1),n(2),n(3),n(4),width,height,layers,n(8),size,b.data());
            else glCompressedTexImage3D(n(0),n(1),n(2),width,height,layers,n(6),size,b.data());
        }
        else if(op=="glFramebufferTextureLayer") glFramebufferTextureLayer(n(0),n(1),ref(texture,n(2)),n(3),n(4));
        else if(op=="glTexStorage2D") glTexStorage2D(n(0),n(1),n(2),bounded(n(3),4096),bounded(n(4),4096));
        else if(op=="glTexParameteri") glTexParameteri(n(0),n(1),n(2));
        else if(op=="glActiveTexture") glActiveTexture(n(0));
        else if(op=="glPixelStorei"){
            check(n(0)==GL_UNPACK_ALIGNMENT || n(0)==GL_PACK_ALIGNMENT || (n(0)==GL_UNPACK_ROW_LENGTH && n(1)==0),"unsupported pixel storage");
            glPixelStorei(n(0),n(1));
        }
        else if(op=="glVertexAttribPointer"){
            GLint bound;
            glGetIntegerv(GL_ARRAY_BUFFER_BINDING,&bound);
            check(bound,"client vertex arrays unsupported");
            glVertexAttribPointer(n(0),n(1),n(2),n(3),n(4),reinterpret_cast<void*>(bounded(n(5),32<<20)));
        } else if(op=="glEnableVertexAttribArray") glEnableVertexAttribArray(n(0));
        else if(op=="glDisableVertexAttribArray") glDisableVertexAttribArray(n(0));
        else if(op=="glClearColor") glClearColor(f(0),f(1),f(2),f(3));
        else if(op=="glClear") glClear(n(0));
        else if(op=="glViewport") glViewport(n(0),n(1),n(2),n(3));
        else if(op=="glScissor") glScissor(n(0),n(1),n(2),n(3));
        else if(op=="glEnable") glEnable(n(0));
        else if(op=="glDisable") glDisable(n(0));
        else if(op=="glBlendFuncSeparate") glBlendFuncSeparate(n(0),n(1),n(2),n(3));
        else if(op=="glBlendEquationSeparate") glBlendEquationSeparate(n(0),n(1));
        else if(op=="glColorMask") glColorMask(n(0),n(1),n(2),n(3));
        else if(op=="glDepthFunc") glDepthFunc(n(0));
        else if(op=="glDepthMask") glDepthMask(n(0));
        else if(op=="glClearStencil") glClearStencil(n(0));
        else if(op=="glStencilMask") glStencilMask(n(0));
        else if(op=="glStencilMaskSeparate") glStencilMaskSeparate(n(0),n(1));
        else if(op=="glStencilFunc") glStencilFunc(n(0),n(1),n(2));
        else if(op=="glStencilFuncSeparate") glStencilFuncSeparate(n(0),n(1),n(2),n(3));
        else if(op=="glStencilOp") glStencilOp(n(0),n(1),n(2));
        else if(op=="glStencilOpSeparate") glStencilOpSeparate(n(0),n(1),n(2),n(3));
        else if(op=="glGenerateMipmap") glGenerateMipmap(n(0));
        else if(op=="glUniformMatrix4fv"){
            int count=bounded(n(1),4096);
            auto b=blob(a.at(3));
            check(b.size()==64u*count,"matrix size mismatch");
            vector<float> values(16*count);
            if(count) memcpy(values.data(),b.data(),b.size());
            glUniformMatrix4fv(location(n(0)),count,n(2),values.data());
        }
        else if(op=="glUniformMatrix2fv"){
            int count=bounded(n(1),4096);
            auto b=blob(a.at(3));
            check(b.size()==16u*count,"matrix size mismatch");
            vector<float> values(4*count);
            if(count) memcpy(values.data(),b.data(),b.size());
            glUniformMatrix2fv(location(n(0)),count,n(2),values.data());
        }
        else if(op=="glUniformMatrix3fv"){
            int count=bounded(n(1),4096);
            auto b=blob(a.at(3));
            check(b.size()==36u*count,"matrix size mismatch");
            vector<float> values(9*count);
            if(count) memcpy(values.data(),b.data(),b.size());
            glUniformMatrix3fv(location(n(0)),count,n(2),values.data());
        }
        else if(op=="glUniform1iv"||op=="glUniform2iv"||op=="glUniform3iv"||op=="glUniform4iv"){
            int components=op[9]-'0',count=bounded(n(1),4096);
            auto b=blob(a.at(2));
            check(b.size()==4u*components*count,"uniform size mismatch");
            vector<GLint> values(count*components);
            if(count) memcpy(values.data(),b.data(),b.size());
            const auto upload=std::array{glUniform1iv,glUniform2iv,glUniform3iv,glUniform4iv};
            upload.at(components-1)(location(n(0)),count,values.data());
        }
        else if(op=="glUniform1uiv"||op=="glUniform2uiv"||op=="glUniform3uiv"||op=="glUniform4uiv"){
            int components=op[9]-'0',count=bounded(n(1),4096);
            auto b=blob(a.at(2));
            check(b.size()==4u*components*count,"uniform size mismatch");
            vector<GLuint> values(count*components);
            if(count) memcpy(values.data(),b.data(),b.size());
            const auto upload=std::array{glUniform1uiv,glUniform2uiv,glUniform3uiv,glUniform4uiv};
            upload.at(components-1)(location(n(0)),count,values.data());
        }
        else if(op=="glVertexAttrib4f") glVertexAttrib4f(n(0),f(1),f(2),f(3),f(4));
        else if(op=="glVertexAttribDivisor") glVertexAttribDivisor(n(0),n(1));
        else if(op=="glBlendColor") glBlendColor(f(0),f(1),f(2),f(3));
        else if(op=="glBlendFunc") glBlendFunc(n(0),n(1));
        else if(op=="glBlendEquation") glBlendEquation(n(0));
        else if(op=="glReadBuffer") glReadBuffer(live&&n(0)==GL_BACK?GL_COLOR_ATTACHMENT0:n(0));
        else if(op=="glBlitFramebuffer") glBlitFramebuffer(n(0),n(1),n(2),n(3),n(4),n(5),n(6),n(7),n(8),n(9));
        else if(op=="glCopyTexImage2D") glCopyTexImage2D(n(0),n(1),n(2),n(3),n(4),bounded(n(5),4096),bounded(n(6),4096),n(7));
        else if(op=="glCopyTexSubImage2D") glCopyTexSubImage2D(n(0),n(1),n(2),n(3),n(4),n(5),bounded(n(6),4096),bounded(n(7),4096));
        else if(op=="glCopyBufferSubData") glCopyBufferSubData(n(0),n(1),n(2),n(3),bounded(n(4),32<<20));
        else if(op=="glCompressedTexImage2D"){
            int size=bounded(n(6),32<<20);
            auto b=blob(a.at(7));
            check(b.size()==size_t(size),"bad compressed texture size");
            glCompressedTexImage2D(n(0),n(1),n(2),bounded(n(3),4096),bounded(n(4),4096),n(5),size,b.data());
        }
        else if(op=="glCullFace") glCullFace(n(0));
        else if(op=="glFrontFace") glFrontFace(n(0));
        else if(op=="glDrawElements"){
            GLint bound;
            glGetIntegerv(GL_ELEMENT_ARRAY_BUFFER_BINDING,&bound);
            check(bound,"client indices unsupported");
            glDrawElements(n(0),bounded(n(1),1<<22),n(2),reinterpret_cast<void*>(bounded(n(3),32<<20)));
            draw=true;
        } else if(op=="glDrawArraysInstanced"){
            glDrawArraysInstanced(n(0),n(1),bounded(n(2),1<<22),bounded(n(3),4096)); draw=true;
        } else if(op=="glDrawElementsInstanced"){
            GLint bound;
            glGetIntegerv(GL_ELEMENT_ARRAY_BUFFER_BINDING,&bound);
            check(bound,"client indices unsupported");
            glDrawElementsInstanced(n(0),bounded(n(1),1<<22),n(2),reinterpret_cast<void*>(bounded(n(3),32<<20)),bounded(n(4),4096));
            draw=true;
        } else if(op=="glDrawArrays"){
            glDrawArrays(n(0),n(1),bounded(n(2),1<<22)); draw=true;
        } else ++ignored[op];
        if(live) continue; // Checked once per frame.
        auto err=glGetError();
        if(err && ++errors<=16) cerr<<"line "<<lineNo<<" "<<op<<" GL error 0x"<<hex<<err<<dec<<'\n';
        if(draw){
            check(!err && ++draws<=100000,"draw failed or limit reached");
            if(stop && draws<stop) continue;
            pixels.resize(w*h*4);
            GLint read,drawTarget;
            glGetIntegerv(GL_READ_FRAMEBUFFER_BINDING,&read);
            glGetIntegerv(GL_DRAW_FRAMEBUFFER_BINDING,&drawTarget);
            glBindFramebuffer(GL_READ_FRAMEBUFFER,drawTarget);
            glPixelStorei(GL_PACK_ALIGNMENT,1);
            glReadPixels(0,0,w,h,GL_RGBA,GL_UNSIGNED_BYTE,pixels.data());
            glBindFramebuffer(GL_READ_FRAMEBUFFER,read);
            check(!glGetError(),"readback failed");
            int changed=0;
            for(int i=0;i<w*h;i++)changed+=(pixels[4*i]|pixels[4*i+1]|pixels[4*i+2])!=0;
            if(changed>peak){peak=changed;peakDraw=draws;}
            if(draws==stop) break;
        }
    } catch(const exception &e) {
        // One bad command must not close a running game.
        if(!live) throw;
        if(++errors<=16) cerr<<"line "<<lineNo<<" "<<line.substr(0,120)<<": "<<e.what()<<'\n';
    }
    if(live) { live->leave(); return 0; }
    for(auto &entry:ignored) cerr<<"ignored "<<entry.first<<" x"<<entry.second<<'\n';
    check(draws && (!stop||stop==draws),"requested draw missing");
    ofstream out(argv[2],ios::binary);
    out<<"P6\n"<<w<<" "<<h<<"\n255\n";
    int varying=0;
    for(int y=h-1;y>=0;y--) for(int x=0;x<w;x++){
        auto p=&pixels[4*(y*w+x)];
        varying+=memcmp(p,pixels.data(),3)!=0;
        out.write(reinterpret_cast<char*>(p),3);
    }
    out.close();
    check(out.good(),"write failed");
    cerr<<"draws "<<draws<<" errors "<<errors<<" pixels unlike bottom left "<<varying
        <<(stop?" selected nonblack ":" peak nonblack ")<<peak<<" at draw "<<peakDraw<<'\n';
    return errors?2:0;
} catch(const exception &e){ cerr<<"line "<<lineNo<<": "<<e.what()<<'\n'; return 1; }
