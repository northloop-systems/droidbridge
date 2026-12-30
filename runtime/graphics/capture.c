extern long write(int,const void*,unsigned long);
// Diagnostic GLES command capture for the bounded ARM64 boot probe.
extern int dprintf(int,const char*,...);
extern unsigned long strlen(const char*);
extern void *realloc(void*,unsigned long);
extern void free(void*);
extern long read(int,void*,unsigned long);
extern int strcmp(const char*,const char*);
extern int sscanf(const char*,const char*,...);
typedef unsigned U;
typedef unsigned char B;
static unsigned budget=768*1024*1024;
static int draws;
#define DRAW_LIMIT 90000
#define LOG(fmt,...) do { if(!full()) say("DGL gl" fmt "\n",__VA_ARGS__); } while(0)
// A live viewer reads the same commands from a pipe. There, data follows its
// line as raw bytes ("#SIZE") and nothing is limited, since nothing is stored.
typedef __builtin_va_list va_list;
extern int open(const char*,int,...),vdprintf(int,const char*,va_list),vsnprintf(char*,unsigned long,const char*,va_list);
extern void _exit(int) __attribute__((noreturn));
static int live=-1; // -1 unknown, 0 text log, otherwise the pipe.
static char queue[1<<20];
static unsigned long queued;
static int streaming(void){
    if(live<0){live=open("/ddb-live/gl",02000001);if(live<0)live=0;} // O_WRONLY|O_CLOEXEC
    return live>0;
}
static void drain(const char *p,unsigned long n){
    while(n){
        long done=write(live,p,n);
        if(done<=0)_exit(0); // The window was closed.
        p+=done;n-=done;
    }
}
static void flush(void){drain(queue,queued);queued=0;}
static void enqueue(const void *p,unsigned long n){
    if(n>sizeof queue-queued)flush();
    if(n>sizeof queue){drain(p,n);return;}
    __builtin_memcpy(queue+queued,p,n);queued+=n;
}
static int full(void){return !streaming()&&draws>=DRAW_LIMIT;}
__attribute__((format(printf,1,2))) static void say(const char *format,...){
    va_list args;
    __builtin_va_start(args,format);
    if(streaming()){
        char line[1024];
        int n=vsnprintf(line,sizeof line,format,args);
        if(n>0&&n<(int)sizeof line)enqueue(line,n);
    } else vdprintf(2,format,args);
    __builtin_va_end(args);
}
// The viewer leaves this file when its GPU takes ASTC. Without the extension
// Unity unpacks every ASTC texture on the emulated CPU, which stalls frames.
#define ASTC "GL_KHR_texture_compression_astc_ldr"
extern int access(const char*,int);
static int astc(void){
    static int known=-1;
    if(known<0)known=access("/ddb-live/astc",0)==0;
    return known;
}
// Asks the viewer something that only the real OpenGL knows, which waits until it has
// done all before. The answer is a text of its own memory, or 0 without a viewer.
__attribute__((format(printf,2,3))) static char *ask(long *size,const char *format,...){
    static int answers=-1;
    if(!streaming())return 0;
    if(answers<0)answers=open("/ddb-live/gl-answer",02000000); // O_RDONLY|O_CLOEXEC
    if(answers<0)return 0;
    char line[1024];
    va_list args;
    __builtin_va_start(args,format);
    int n=vsnprintf(line,sizeof line,format,args);
    __builtin_va_end(args);
    if(n<=0||n>=(int)sizeof line)return 0;
    say("DGL ask %s\n",line);
    flush();
    U length;
    long have=0,want=sizeof length;
    char *text=0,*to=(char*)&length;
    while(have<want){
        long done=read(answers,to+have,want-have);
        if(done<=0)_exit(0); // The window was closed.
        have+=done;
        if(have==want&&!text){
            text=realloc(0,length+1ul);
            if(!text)_exit(1);
            text[length]=0;
            to=text;have=0;want=length;
        }
    }
    if(size)*size=length;
    return text;
}
/// Called by the EGL library when a frame is complete.
void ddb_gl_swap(void){if(streaming()){say("DGL swap\n");flush();}}
/// Called by the EGL library when the app has chosen another size for its frames.
// Both are the whole window until the app says otherwise.
static int view_now[4],scissor_now[4];
void ddb_gl_size(int width,int height){
    if(!view_now[2]){view_now[2]=scissor_now[2]=width;view_now[3]=scissor_now[3]=height;}
    if(streaming()){say("DGL size %d %d\n",width,height);flush();}}
static unsigned usage_suffix;
static void blob(const void *p,long n){
    if(streaming()){
        if(!p||n<0)say("-");else say("#%ld",n);
        if(usage_suffix)say(" %u\n",usage_suffix);else say("\n");
        if(p&&n>0)enqueue(p,n);
        return;
    }
    if(!p||n<0||n>budget){if(usage_suffix)dprintf(2,"- %u\n",usage_suffix);else write(2,"-\n",2);return;}
    budget-=n;
    write(2,"x",1);
    const unsigned char *b=p;
    char text[4096];
    const char *hex="0123456789abcdef";
    while(n){
        int count=n>2048?2048:n;
        for(int i=0;i<count;i++){unsigned v=*b++;text[2*i]=hex[v>>4];text[2*i+1]=hex[v&15];}
        write(2,text,count*2);n-=count;
    }
    if(usage_suffix)dprintf(2," %u\n",usage_suffix);else write(2,"\n",1);
}
/// How many bytes a pixel takes, or 0 if the viewer cannot take such pixels.
static int pixel(U fmt,U type){
    if(type==0x8363||type==0x8033||type==0x8034)return 2;
    int channels=fmt==0x1908?4:fmt==0x1907?3:fmt==0x8227||fmt==0x190a?2:fmt==0x1903||fmt==0x1906||fmt==0x1909?1:0;
    return type==0x1401?channels:type==0x140b?channels*2:type==0x1406?channels*4:0;
}
/// Every row but the last one ends at a multiple of this many bytes.
static int unpack_alignment=4;
static long volume(int w,int h,int layers,U fmt,U type){
    int each=pixel(fmt,type);
    if(w<=0||h<=0||layers<=0||w>4096||h>4096||layers>2048||!each)return -1;
    long row=(long)w*each,stride=(row+unpack_alignment-1)/unpack_alignment*unpack_alignment;
    return stride*((long)h*layers-1)+row;
}
static long pixels(int w,int h,U fmt,U type){return volume(w,h,1,fmt,type);}
#define TRACE(s) do { if(!streaming()) write(2,"GLES probe: " s "\n",sizeof("GLES probe: " s)); } while(0)
const char *glGetString(unsigned name){
    TRACE("string");
    switch(name){
    case 0x1f00:return "DroidBridge";
    case 0x1f01:return "Diagnostic";
    case 0x1f02:return "OpenGL ES 3.0";
    case 0x8b8c:return "OpenGL ES GLSL ES 3.00";
    case 0x1f03:return astc()?ASTC:"";
    default:return "";
    }
}
unsigned glGetError(void){return 0;}
void glGetFloatv(unsigned n,float *v){if(v)*v=1;}
void glGetBooleanv(unsigned n,unsigned char *v){if(v)*v=0;}
void glFlush(void){}
void glFinish(void){}
#define IGNORE(name,...) void gl##name(__VA_ARGS__){}
void glEnable(U n){LOG("Enable %u",n);}
void glDisable(U n){LOG("Disable %u",n);}
B glIsEnabled(U n){return 0;}
void glDepthFunc(U n){LOG("DepthFunc %d",n);}
void glDepthMask(B n){LOG("DepthMask %d",n);}
IGNORE(DepthRangef,float a,float b)
IGNORE(ClearDepthf,float a)
void glClearStencil(int a){LOG("ClearStencil %d",a);}
void glColorMask(B a,B b,B c,B d){LOG("ColorMask %d %d %d %d",a,b,c,d);}
void glCullFace(U a){LOG("CullFace %d",a);}
void glFrontFace(U a){LOG("FrontFace %d",a);}
void glPolygonOffset(float a,float b){LOG("PolygonOffset %.9g %.9g",a,b);}
void glBlendFunc(U a,U b){LOG("BlendFunc %d %d",a,b);}
void glBlendFuncSeparate(U a,U b,U c,U d){LOG("BlendFuncSeparate %d %d %d %d",a,b,c,d);}
void glBlendEquation(U a){LOG("BlendEquation %d",a);}
void glBlendEquationSeparate(U a,U b){LOG("BlendEquationSeparate %d %d",a,b);}
void glBlendColor(float a,float b,float c,float d){LOG("BlendColor %.9g %.9g %.9g %.9g",a,b,c,d);}
void glStencilMask(U a){LOG("StencilMask %u",a);}
void glStencilMaskSeparate(U a,U b){LOG("StencilMaskSeparate %u %u",a,b);}
void glStencilFunc(U a,int b,U c){LOG("StencilFunc %u %d %u",a,b,c);}
void glStencilFuncSeparate(U a,U b,int c,U d){LOG("StencilFuncSeparate %u %u %d %u",a,b,c,d);}
void glStencilOp(U a,U b,U c){LOG("StencilOp %u %u %u",a,b,c);}
void glStencilOpSeparate(U a,U b,U c,U d){LOG("StencilOpSeparate %u %u %u %u",a,b,c,d);}
void glPixelStorei(U a,int b){if(a==0x0cf5&&(b==1||b==2||b==4||b==8))unpack_alignment=b;LOG("PixelStorei %d %d",a,b);}

#define UNITS 96
/* What is bound and set now. An app reads it to put it back later, and calls it by its own names, which only this side knows. */
static U unit,program_now,render_now,textures_now[UNITS][4];
static const U texture_kinds[4]={0x0de1,0x8513,0x8c1a,0x806f},texture_names[4]={0x8069,0x8514,0x8c1d,0x806a};
void glViewport(int a,int b,int c,int d){view_now[0]=a;view_now[1]=b;view_now[2]=c;view_now[3]=d;LOG("Viewport %d %d %d %d",a,b,c,d);}
void glScissor(int a,int b,int c,int d){scissor_now[0]=a;scissor_now[1]=b;scissor_now[2]=c;scissor_now[3]=d;LOG("Scissor %d %d %d %d",a,b,c,d);}
void glActiveTexture(U a){unit=a-0x84c0;LOG("ActiveTexture %d",a);}
void glBindTexture(U a,U b){
    for(int i=0;i<4;i++)if(a==texture_kinds[i]&&unit<UNITS)textures_now[unit][i]=b;
    LOG("BindTexture %d %d",a,b);}
static U bound[65536];
// Each vertex array has its own index buffer, and the app may also have both its
// vertices and its indices in its own memory. Those go along with each draw.
#define ARRAYS 65536
#define ATTRIBUTES 16
static U array,index_buffer[ARRAYS];
static struct attribute {const unsigned char *data;int size,stride;U type;B normalized,on,own;} attributes[ATTRIBUTES];
void glBindBuffer(U a,U b){
    if(a<65536)bound[a]=b;
    if(a==0x8893&&array<ARRAYS)index_buffer[array]=b;
    LOG("BindBuffer %d %d",a,b);
}
// Whether each can be drawn into is asked again only after it has changed.
static U drawn,read_from;
static struct {U id,status;} framebuffers[1024];
static void changed(U target){framebuffers[(target==0x8ca8?read_from:drawn)%1024].status=0;}
void glBindFramebuffer(U a,U b){if(a!=0x8ca8)drawn=b;if(a!=0x8ca9)read_from=b;LOG("BindFramebuffer %d %d",a,b);}
void glBindRenderbuffer(U a,U b){render_now=b;LOG("BindRenderbuffer %u %u",a,b);}
void glBindVertexArray(U a){array=a;bound[0x8893]=a<ARRAYS?index_buffer[a]:~0u;LOG("BindVertexArray %d",a);}
IGNORE(BindSampler,U a,U b)
void glUseProgram(U a){program_now=a;LOG("UseProgram %d",a);}
static int state(U name,int *v){
    for(int i=0;i<4;i++)if(name==texture_names[i]){*v=unit<UNITS?textures_now[unit][i]:0;return 1;}
    switch(name){
    case 0x0ba2:__builtin_memcpy(v,view_now,sizeof view_now);return 1;
    case 0x0c10:__builtin_memcpy(v,scissor_now,sizeof scissor_now);return 1;
    case 0x84e0:*v=0x84c0+unit;return 1;
    case 0x8b8d:*v=program_now;return 1;
    case 0x8ca7:*v=render_now;return 1;
    case 0x8ca6:*v=drawn;return 1;
    case 0x8caa:*v=read_from;return 1;
    case 0x85b5:*v=array;return 1;
    case 0x8894:*v=bound[0x8892];return 1;
    case 0x8895:*v=bound[0x8893];return 1;
    }
    return 0;
}
void glGetIntegerv(unsigned name,int *v){
    if(!v)return;
    switch(name){
    case 0x821d:TRACE("extensions");*v=astc();break;
    case 0x821b:*v=3;break;
    case 0x8073:case 0x88ff:case 0x8a34:*v=256;break;
    case 0x8a30:*v=16384;break;
    case 0x8a2f:*v=24;break;
    case 0x8824:case 0x8cdf:*v=4;break;
    case 0x8dfb:case 0x8dfd:*v=256;break;
    case 0xd33:case 0x851c:case 0x84e8:*v=2048;break;
    case 0x8869:case 0x8872:case 0x8b4c:*v=16;break;
    case 0x8b4d:*v=32;break;
    case 0x8b9a:case 0x8b9b:{ // How pixels can be read from this framebuffer
        long size;
        char *real=ask(&size,"integer %u",name);
        if(!real||sscanf(real,"%d",v)!=1||!*v)*v=name==0x8b9b?0x1908:0x1401;
        free(real);
        break;}
    default:if(!state(name,v))*v=0;
    }
}
void glEnableVertexAttribArray(U a){if(!array&&a<ATTRIBUTES)attributes[a].on=1;LOG("EnableVertexAttribArray %d",a);}
void glDisableVertexAttribArray(U a){if(!array&&a<ATTRIBUTES)attributes[a].on=0;LOG("DisableVertexAttribArray %d",a);}
IGNORE(LineWidth,float a)
IGNORE(Hint,U a,U b)
void glClearColor(float a,float b,float c,float d){LOG("ClearColor %.9g %.9g %.9g %.9g",a,b,c,d);}
void glClear(U m){LOG("Clear %u",m);}
IGNORE(SampleCoverage,float a,B b)
void glVertexAttrib4f(U i,float a,float b,float c,float d){LOG("VertexAttrib4f %u %.9g %.9g %.9g %.9g",i,a,b,c,d);}
void glVertexAttrib4fv(U i,const float *v){if(v)glVertexAttrib4f(i,v[0],v[1],v[2],v[3]);}
void glReadBuffer(U a){LOG("ReadBuffer %u",a);}
IGNORE(DrawBuffers,int n,const U *b)
void glGetShaderPrecisionFormat(U a,U b,int *r,int *p){r[0]=r[1]=127;*p=23;}
static U next=1;
U glCreateShader(U type){LOG("CreateShader %u %u",type,next);return next++;}
U glCreateProgram(void){LOG("CreateProgram %u",next);return next++;}
// What a linked program has, asked once when the app wants to know any of it.
struct active {B attribute;int location,size;U type;const char *name;};
static struct program {U id;int linked,count;char *text,*log;struct active *all;} *programs;
static int program_count;
static struct program *known(U id){
    for(int i=0;i<program_count;i++)if(programs[i].id==id)return &programs[i];
    return 0;
}
static void forget_program(U id){
    struct program *p=known(id);
    if(!p)return;
    free(p->text);free(p->all);
    *p=programs[--program_count];
}
// One line for each: "a" or "u", location, type, size, name. First whether it is linked,
// and at the end, after an empty line, what the compiler said.
static struct program *look(U id){
    struct program *p=known(id);
    if(p)return p;
    char *text=ask(0,"program %u",id);
    if(!text)return 0;
    struct program new={.id=id,.linked=text[0]=='1',.text=text,.log=""};
    char *line=text;
    while(*line&&*line!='\n')line++;
    if(*line)line++;
    while(*line&&*line!='\n'){
        char kind;
        struct active item;
        int name=0;
        char *end=line;
        while(*end&&*end!='\n')end++;
        if(sscanf(line,"%c %d %u %d %n",&kind,&item.location,&item.type,&item.size,&name)>=4&&name){
            item.attribute=kind=='a';
            item.name=line+name;
            new.all=realloc(new.all,(new.count+1)*sizeof item);
            new.all[new.count++]=item;
        }
        line=*end?end+1:end;
        *end=0;
    }
    if(*line)new.log=line+1;
    programs=realloc(programs,(program_count+1)*sizeof new);
    programs[program_count]=new;
    return &programs[program_count++];
}
static struct active *active_at(struct program *p,B attribute,U index){
    for(int i=0;i<p->count;i++)if(p->all[i].attribute==attribute&&!index--)return &p->all[i];
    return 0;
}
static void give_name(const char *from,int cap,int *len,char *out){
    int n=0;
    if(cap>0&&out){while(n<cap-1&&from[n]){out[n]=from[n];n++;}out[n]=0;}
    if(len)*len=n;
}
// "a", "a[0]" and "a[3]" are places in the array that is called "a[0]".
static int find_active(struct program *p,B attribute,const char *name){
    unsigned long n=strlen(name);
    int index=0;
    const char *bracket=0;
    for(const char *c=name;*c;c++)if(*c=='[')bracket=c;
    if(bracket&&sscanf(bracket,"[%d]",&index)==1)n=bracket-name;
    for(int i=0;i<p->count;i++){
        struct active *a=&p->all[i];
        if(a->attribute!=attribute||a->location<0)continue;
        if(!strcmp(a->name,name))return a->location;
        unsigned long m=strlen(a->name);
        if(m==n+3&&!strcmp(a->name+n,"[0]")&&!__builtin_strncmp(a->name,name,n))return index>=0&&index<a->size?a->location+index:-1;
    }
    return -1;
}
// Without a viewer: the simple standalone uniforms emitted by Unity's GLES translator.
struct declaration { U owner,type; int count; char name[100]; };
#define DECLARATIONS 16384
static struct declaration declarations[DECLARATIONS];
static int used;
static void declare(U owner,struct declaration item){
    for(int i=0;i<used;i++)
        if(declarations[i].owner==owner && !strcmp(declarations[i].name,item.name))return;
    item.owner=owner;
    if(used<DECLARATIONS){declarations[used++]=item;return;}
    // Unity does not set what it is not told about, so its shader draws nothing.
    static int told;
    if(!told++)dprintf(2,"GLES: too many uniforms, parts of the picture will be missing\n");
}
// Unity loads its shaders again for each scene, so the old ones must make room.
static void forget(U owner){
    int kept=0;
    for(int i=0;i<used;i++)if(declarations[i].owner!=owner){if(kept!=i)declarations[kept]=declarations[i];kept++;}
    used=kept;
}
static void reflect(U shader,char *source){
    for(char *p=source;*p;p++){
        if(*p!='u'||__builtin_strncmp(p,"uniform ",8))continue;
        char type[24],precision[24];
        struct declaration item={.count=1};
        if(sscanf(p+8,"%23s",precision)!=1)continue;
        char *start=p+8;
        if(!strcmp(precision,"mediump")||!strcmp(precision,"highp")||!strcmp(precision,"lowp")){
            while(*start==' '||*start=='\t')start++;
            start+=strlen(precision);
        }
        if(sscanf(start,"%23s %95[a-zA-Z0-9_][%d]",type,item.name,&item.count)<2)continue;
        if(!strcmp(type,"float"))item.type=0x1406;
        else if(!strcmp(type,"vec2"))item.type=0x8b50;
        else if(!strcmp(type,"vec3"))item.type=0x8b51;
        else if(!strcmp(type,"vec4"))item.type=0x8b52;
        else if(!strcmp(type,"sampler2D"))item.type=0x8b5e;
        else continue;
        if(item.count>1)__builtin_memcpy(item.name+strlen(item.name),"[0]",4);
        declare(shader,item);
    }
}
void glShaderSource(U s,int count,const char **strings,const int *lengths){if(full())return;static char source[262145];int total=0;for(int i=0;i<count;i++){long n=lengths&&lengths[i]>=0?(long)lengths[i]:(long)strlen(strings[i]);if(n>262144-total)return;for(int j=0;j<n;j++)source[total++]=strings[i][j];}source[total]=0;reflect(s,source);say("DGL glShaderSource %u ",s);blob(source,total);}
void glCompileShader(U s){LOG("CompileShader %d",s);}
void glAttachShader(U p,U s){
    for(int i=0,n=used;i<n;i++)if(declarations[i].owner==s)declare(p,declarations[i]);
    LOG("AttachShader %d %d",p,s);
}
IGNORE(DetachShader,U p,U s)
void glDeleteShader(U s){if(s)forget(s);LOG("DeleteShader %u",s);}
void glDeleteProgram(U p){if(p){forget(p);forget_program(p);}LOG("DeleteProgram %u",p);}
void glBindAttribLocation(U p,U i,const char *name){if(full())return;say("DGL glBindAttribLocation %u %u ",p,i);blob(name,strlen(name));}
void glLinkProgram(U p){forget_program(p);LOG("LinkProgram %d",p);}
IGNORE(ValidateProgram,U p)
void glGetShaderiv(U s,U key,int *v){*v=key==0x8b81;}
void glGetProgramiv(U p,U key,int *v){
    struct program *real=look(p);
    if(real){
        int longest=0,number=0;
        B attribute=key==0x8b89||key==0x8b8a;
        for(int i=0;i<real->count;i++){
            if(real->all[i].attribute!=attribute)continue;
            int n=strlen(real->all[i].name)+1;
            number++;
            if(n>longest)longest=n;
        }
        switch(key){
        case 0x8b82:*v=real->linked;break;
        case 0x8b83:*v=1;break;
        case 0x8b84:*v=real->log[0]?strlen(real->log)+1:0;break;
        case 0x8b86:case 0x8b89:*v=number;break;
        case 0x8b87:case 0x8b8a:*v=longest;break;
        default:*v=0;
        }
        return;
    }
    *v=key==0x8b82||key==0x8b83;
    if(key==0x8b87)*v=100;
    if(key==0x8b86)for(int i=0;i<used;i++)if(declarations[i].owner==p)(*v)++;
}
static void give_active(struct program *p,B attribute,U index,int cap,int *len,int *size,U *type,char *name){
    struct active *a=active_at(p,attribute,index);
    give_name(a?a->name:"",cap,len,name);
    if(a&&size)*size=a->size;
    if(a&&type)*type=a->type;
}
void glGetActiveUniform(U p,U index,int cap,int *len,int *size,U *type,char *name){
    struct program *real=look(p);
    if(real){give_active(real,0,index,cap,len,size,type,name);return;}
    for(int i=0;i<used;i++){
        struct declaration *d=&declarations[i];
        if(d->owner!=p||index--)continue;
        *size=d->count;*type=d->type;
        int n=0;
        if(cap>0){while(n<cap-1&&d->name[n]){name[n]=d->name[n];n++;}name[n]=0;}
        if(len)*len=n;
        return;
    }
}
void glGetShaderInfoLog(U s,int size,int *len,char *out){if(len)*len=0;if(size&&out)*out=0;}
void glGetProgramInfoLog(U p,int size,int *len,char *out){
    struct program *real=look(p);
    give_name(real?real->log:"",size,len,out);
}
int glGetUniformLocation(U p,const char *name){
    static int id;
    if(!name)return -1;
    struct program *real=look(p);
    if(real)return find_active(real,0,name);
    unsigned len=strlen(name);
    if(len>128)return -1;
    char buf[257];const char *hex="0123456789abcdef";
    for(unsigned i=0;i<len;i++){unsigned char c=name[i];buf[2*i]=hex[c>>4];buf[2*i+1]=hex[c&15];}
    buf[2*len]=0;
    LOG("GetUniformLocation %u x%s %d",p,buf,id);
    return id++;
}
int glGetAttribLocation(U p,const char *name){
    struct program *real=name?look(p):0;
    return real?find_active(real,1,name):-1;
}
U glGetUniformBlockIndex(U p,const char *name){return ~0u;}
IGNORE(UniformBlockBinding,U p,U i,U binding)
void glUniform1i(int loc,int v){LOG("Uniform1i %d %d",loc,v);}
#define VECTOR(N) void glUniform##N##fv(int loc,int count,const float *p){if(full())return;say("DGL glUniform" #N "fv %d %d ",loc,count);blob(p,4L*N*count);}
VECTOR(1)
VECTOR(2)
VECTOR(3)
void glUniform1f(int loc,float v){glUniform1fv(loc,1,&v);}
void glUniform4fv(int loc,int count,const float *p){if(full())return;say("DGL glUniform4fv %d %d ",loc,count);blob(p,16L*count);}
void glUniform4f(int loc,float x,float y,float z,float w){float v[4]={x,y,z,w};glUniform4fv(loc,1,v);}
void glUniformMatrix4fv(int loc,int count,B transpose,const float *p){if(full())return;say("DGL glUniformMatrix4fv %d %d %d ",loc,count,transpose);blob(p,64L*count);}
void glUniformMatrix3fv(int loc,int count,B transpose,const float *p){if(full())return;say("DGL glUniformMatrix3fv %d %d %d ",loc,count,transpose);blob(p,36L*count);}
void glUniformMatrix2fv(int loc,int count,B transpose,const float *p){if(full())return;say("DGL glUniformMatrix2fv %d %d %d ",loc,count,transpose);blob(p,16L*count);}
void glUniform2f(int loc,float a,float b){float v[2]={a,b};glUniform2fv(loc,1,v);}
void glUniform3f(int loc,float a,float b,float c){float v[3]={a,b,c};glUniform3fv(loc,1,v);}
#define INTEGERS(N) \
void glUniform##N##iv(int loc,int count,const int *p){if(full())return;say("DGL glUniform" #N "iv %d %d ",loc,count);blob(p,4L*N*count);} \
void glUniform##N##uiv(int loc,int count,const U *p){if(full())return;say("DGL glUniform" #N "uiv %d %d ",loc,count);blob(p,4L*N*count);}
INTEGERS(1)
INTEGERS(2)
INTEGERS(3)
INTEGERS(4)
void glUniform2i(int loc,int a,int b){int v[2]={a,b};glUniform2iv(loc,1,v);}
void glUniform3i(int loc,int a,int b,int c){int v[3]={a,b,c};glUniform3iv(loc,1,v);}
void glUniform4i(int loc,int a,int b,int c,int d){int v[4]={a,b,c,d};glUniform4iv(loc,1,v);}
void glGenBuffers(int n,U *p);
void glBufferData(U a,long size,const void *p,U usage);
static int width_of(U type){return type==0x1400||type==0x1401?1:type==0x1402||type==0x1403||type==0x140b?2:4;}
static U index_at(const void *p,U type,int i){
    return type==0x1401?((const unsigned char*)p)[i]:type==0x1403?((const unsigned short*)p)[i]:((const U*)p)[i];
}
// Sends vertices FIRST to LAST of all attributes that are in the app's memory.
// They are the first ones for the viewer. Attributes that lie between each
// other are sent once.
static void send_vertices(U first,U last){
    static U buffers[ATTRIBUTES];
    B sent[ATTRIBUTES]={0};
    if(!buffers[0])glGenBuffers(ATTRIBUTES,buffers);
    for(int i=0;i<ATTRIBUTES;i++){
        struct attribute *a=&attributes[i];
        if(!a->on||!a->own||sent[i])continue;
        const unsigned char *from=a->data,*to=a->data;
        #define TOGETHER(b) ((b)->on&&(b)->own&&(b)->stride==a->stride&&(b)->data-a->data<a->stride&&a->data-(b)->data<a->stride)
        for(int k=i;k<ATTRIBUTES;k++){
            struct attribute *b=&attributes[k];
            if(!TOGETHER(b))continue;
            if(b->data<from)from=b->data;
            const unsigned char *end=b->data+b->size*width_of(b->type);
            if(end>to)to=end;
        }
        LOG("BindBuffer %d %d",0x8892,buffers[i]);
        glBufferData(0x8892,(long)(last-first)*a->stride+(to-from),from+(long)first*a->stride,0x88e0);
        for(int k=i;k<ATTRIBUTES;k++){
            struct attribute *b=&attributes[k];
            if(!TOGETHER(b))continue;
            LOG("VertexAttribPointer %u %d %u %u %d %lu",k,b->size,b->type,b->normalized,b->stride,(unsigned long)(b->data-from));
            sent[k]=1;
        }
    }
    LOG("BindBuffer %d %d",0x8892,bound[0x8892]);
}
static int own_vertices(void){
    if(array)return 0;
    for(int i=0;i<ATTRIBUTES;i++)if(attributes[i].on&&attributes[i].own)return 1;
    return 0;
}
// True if the draw was sent, because something of it was in the app's memory.
static int draw_own(U mode,int count,U type,const void *indices,int instances){
    static unsigned char *copy;
    static long room;
    static U buffer;
    if(bound[0x8893]||!indices||count<=0||full())return 0;
    U low=0;
    if(own_vertices()){
        U high=0;
        low=~0u;
        for(int i=0;i<count;i++){U v=index_at(indices,type,i);if(v<low)low=v;if(v>high)high=v;}
        if(high-low>1<<22)return 0;
        send_vertices(low,high);
    }
    int width=width_of(type);
    if(low){
        if(room<(long)count*width){room=(long)count*width;copy=realloc(copy,room);}
        for(int i=0;i<count;i++){
            U v=index_at(indices,type,i)-low;
            if(width==1)copy[i]=v;else if(width==2)((unsigned short*)copy)[i]=v;else ((U*)copy)[i]=v;
        }
        indices=copy;
    }
    if(!buffer)glGenBuffers(1,&buffer);
    LOG("BindBuffer %d %d",0x8893,buffer);
    glBufferData(0x8893,(long)count*width,indices,0x88e0);
    if(instances>0)LOG("DrawElementsInstanced %u %d %u 0 %d",mode,count,type,instances);
    else LOG("DrawElements %u %d %u 0",mode,count,type);
    LOG("BindBuffer %d 0",0x8893);
    draws++;
    return 1;
}
void glDrawArrays(U mode,int first,int count){if(count>0&&own_vertices()){send_vertices(first,first+count-1);first=0;}LOG("DrawArrays %u %d %d",mode,first,count);draws++;}
void glDrawElements(U mode,int count,U type,const void *indices){if(draw_own(mode,count,type,indices,0))return;LOG("DrawElements %u %d %u %lu",mode,count,type,(unsigned long)indices);draws++;}
void glDrawArraysInstanced(U mode,int first,int count,int instances){if(count>0&&own_vertices()){send_vertices(first,first+count-1);first=0;}LOG("DrawArraysInstanced %u %d %d %d",mode,first,count,instances);draws++;}
void glDrawElementsInstanced(U mode,int count,U type,const void *indices,int instances){if(draw_own(mode,count,type,indices,instances))return;LOG("DrawElementsInstanced %u %d %u %lu %d",mode,count,type,(unsigned long)indices,instances);draws++;}
#define OBJECTS(name) void glGen##name(int n,U *p){if(n>0&&n<=4096&&p){for(int i=0;i<n;i++)p[i]=next++;if(!full()){say("DGL glGen" #name " %d ",n);blob(p,n*4);}}} void glDelete##name(int n,const U *p){if(n>0&&n<=4096&&p&&!full()){say("DGL glDelete" #name " %d ",n);blob(p,n*4);}}
OBJECTS(Buffers)
OBJECTS(Textures)
OBJECTS(VertexArrays)
OBJECTS(Samplers)
OBJECTS(Framebuffers)
OBJECTS(Renderbuffers)
OBJECTS(Queries)
void glBufferData(U a,long size,const void *p,U usage){if(full())return;say("DGL glBufferData %u %ld ",a,size);usage_suffix=usage;blob(p,size);usage_suffix=0;}
void glBufferSubData(U a,long off,long size,const void *p){if(full())return;say("DGL glBufferSubData %u %ld %ld ",a,off,size);blob(p,size);}
// Unity maps vertex and index buffers through the same COPY_WRITE target.
// Mapping lifetime follows the buffer object across target rebindings.
struct mapping {
    U buffer,flags;
    long offset,size;
    _Alignas(64) unsigned char bytes[4*1024*1024];
};
static struct mapping maps[8];
static struct mapping *mapping_for(U buffer){
    for(int i=0;i<8;i++)if(maps[i].buffer==buffer)return &maps[i];
    return 0;
}
void *glMapBufferRange(U target,long offset,long size,U flags){
    if(target>=65536||!bound[target]||offset<0||size<=0||size>(long)sizeof maps[0].bytes||(flags&3)!=2)return 0;
    struct mapping *m=mapping_for(0);
    if(!m||mapping_for(bound[target]))return 0;
    m->buffer=bound[target];m->flags=flags;m->offset=offset;m->size=size;
    return m->bytes;
}
void glFlushMappedBufferRange(U target,long offset,long size){
    if(target>=65536||!bound[target])return;
    struct mapping *m=mapping_for(bound[target]);
    if(m && offset>=0 && size>0 && offset<=m->size-size)
        glBufferSubData(target,m->offset+offset,size,m->bytes+offset);
}
unsigned char glUnmapBuffer(U target){
    if(target>=65536||!bound[target])return 0;
    struct mapping *m=mapping_for(bound[target]);
    if(!m)return 0;
    if(!(m->flags&0x10))glBufferSubData(target,m->offset,m->size,m->bytes);
    m->buffer=0;
    return 1;
}
void glTexParameteri(U a,U b,int c){LOG("TexParameteri %d %d %d",a,b,c);}
void glTexParameterf(U a,U b,float c){LOG("TexParameterf %u %u %.9g",a,b,c);}
IGNORE(TexParameteriv,U a,U b,const int *c)
IGNORE(TexParameterfv,U a,U b,const float *c)
IGNORE(SamplerParameteri,U a,U b,int c)
IGNORE(SamplerParameterf,U a,U b,float c)
void glTexImage2D(U a,int b,int c,int d,int e,int f,U g,U h,const void *p){if(full())return;say("DGL glTexImage2D %u %d %d %d %d %d %u %u ",a,b,c,d,e,f,g,h);blob(p,pixels(d,e,g,h));}
void glTexSubImage2D(U a,int b,int c,int d,int e,int f,U g,U h,const void *p){if(full())return;say("DGL glTexSubImage2D %u %d %d %d %d %d %u %u ",a,b,c,d,e,f,g,h);blob(p,pixels(e,f,g,h));}
void glCompressedTexSubImage2D(U target,int level,int x,int y,int w,int h,U format,int size,const void *data){
    if(full())return;
    say("DGL glCompressedTexSubImage2D %u %d %d %d %d %d %u %d ",target,level,x,y,w,h,format,size);
    blob(data,size);
}
void glTexStorage2D(U a,int b,U c,int d,int e){LOG("TexStorage2D %d %d %d %d %d",a,b,c,d,e);}
void glTexStorage3D(U a,int b,U c,int d,int e,int f){LOG("TexStorage3D %u %d %u %d %d %d",a,b,c,d,e,f);}
void glTexImage3D(U a,int b,int c,int d,int e,int f,int g,U h,U i,const void *p){
    if(full())return;
    say("DGL glTexImage3D %u %d %d %d %d %d %d %u %u ",a,b,c,d,e,f,g,h,i);
    blob(p,volume(d,e,f,h,i));
}
void glTexSubImage3D(U a,int b,int c,int d,int e,int f,int g,int h,U i,U j,const void *p){
    if(full())return;
    say("DGL glTexSubImage3D %u %d %d %d %d %d %d %d %u %u ",a,b,c,d,e,f,g,h,i,j);
    blob(p,volume(f,g,h,i,j));
}
void glCompressedTexImage3D(U target,int level,U format,int w,int h,int layers,int border,int size,const void *data){
    if(full())return;
    say("DGL glCompressedTexImage3D %u %d %u %d %d %d %d %d ",target,level,format,w,h,layers,border,size);
    blob(data,size);
}
void glCompressedTexSubImage3D(U target,int level,int x,int y,int z,int w,int h,int layers,U format,int size,const void *data){
    if(full())return;
    say("DGL glCompressedTexSubImage3D %u %d %d %d %d %d %d %d %u %d ",target,level,x,y,z,w,h,layers,format,size);
    blob(data,size);
}
void glGenerateMipmap(U a){LOG("GenerateMipmap %u",a);}
void glCompressedTexImage2D(U target,int level,U format,int w,int h,int border,int size,const void *data){
    if(full())return;
    say("DGL glCompressedTexImage2D %u %d %u %d %d %d %d ",target,level,format,w,h,border,size);
    blob(data,size);
}
void glCopyTexImage2D(U a,int b,U c,int d,int e,int f,int g,int h){LOG("CopyTexImage2D %u %d %u %d %d %d %d %d",a,b,c,d,e,f,g,h);}
void glCopyTexSubImage2D(U a,int b,int c,int d,int e,int f,int g,int h){LOG("CopyTexSubImage2D %u %d %d %d %d %d %d %d",a,b,c,d,e,f,g,h);}
void glCopyBufferSubData(U a,U b,long c,long d,long e){LOG("CopyBufferSubData %u %u %ld %ld %ld",a,b,c,d,e);}
void glFramebufferTextureLayer(U a,U b,U c,int d,int e){changed(a);LOG("FramebufferTextureLayer %u %u %u %d %d",a,b,c,d,e);}
void glBlitFramebuffer(int a,int b,int c,int d,int e,int f,int g,int h,U i,U j){LOG("BlitFramebuffer %d %d %d %d %d %d %d %d %u %u",a,b,c,d,e,f,g,h,i,j);}
// Not reproduced by the replayer, but logged so a wrong image can be explained.
void glClearBufferfi(U a,int b,float c,int d){LOG("ClearBufferfi %u",a);}
void glClearBufferfv(U a,int b,const float *c){LOG("ClearBufferfv %u",a);}
void glClearBufferuiv(U a,int b,const U *c){LOG("ClearBufferuiv %u",a);}
void glBindBufferRange(U a,U b,U c,long d,long e){LOG("BindBufferRange %u",a);}
void glRenderbufferStorageMultisample(U a,int samples,U b,int c,int d){LOG("RenderbufferStorage %u %u %d %d",a,b,c,d);}
// Queries complete at once and report visible samples.
IGNORE(BeginQuery,U a,U b)
IGNORE(EndQuery,U a)
void glGetQueryiv(U a,U b,int *v){if(v)*v=0;}
void glGetQueryObjectuiv(U a,U b,U *v){if(v)*v=1;}
// Introspection reports nothing beyond what glGetProgramiv advertises.
void glGetActiveAttrib(U p,U index,int cap,int *len,int *size,U *type,char *name){
    struct program *real=look(p);
    if(real)give_active(real,1,index,cap,len,size,type,name);
    else give_name("",cap,len,name);
}
void glGetActiveUniformBlockName(U p,U index,int cap,int *len,char *name){if(len)*len=0;if(cap>0&&name)*name=0;}
void glGetActiveUniformBlockiv(U p,U index,U key,int *v){if(v)*v=0;}
void glGetActiveUniformsiv(U p,int n,const U *index,U key,int *v){for(int i=0;v&&i<n;i++)v[i]=-1;}
void glGetUniformIndices(U p,int n,const char *const *names,U *v){for(int i=0;v&&i<n;i++)v[i]=~0u;}
void glGetUniformiv(U p,int loc,int *v){if(v)*v=0;}
void glGetVertexAttribiv(U i,U key,int *v){if(v)*v=0;}
void glGetTexParameteriv(U a,U key,int *v){if(v)*v=0;}
void glGetFramebufferAttachmentParameteriv(U a,U b,U key,int *v){if(v)*v=0;}
void glGetRenderbufferParameteriv(U a,U key,int *v){if(v)*v=0;}
void glGetInternalformativ(U a,U b,U key,int cap,int *v){for(int i=0;v&&i<cap;i++)v[i]=0;}
void glGetShaderSource(U s,int cap,int *len,char *out){if(len)*len=0;if(cap>0&&out)*out=0;}
const unsigned char *glGetStringi(U name,U index){return (const unsigned char*)(name==0x1f03&&index==0&&astc()?ASTC:"");}
#define IS(name) B glIs##name(U a){return a!=0;}
IS(VertexArray)
IS(Buffer)
IS(Texture)
IS(Framebuffer)
IS(Renderbuffer)
IS(Program)
IS(Shader)
IS(Sampler)
IS(Query)
// No binary formats are advertised, so there is never a binary to exchange.
void glGetProgramBinary(U p,int cap,int *len,U *format,void *out){if(len)*len=0;if(format)*format=0;}
IGNORE(ProgramBinary,U p,U format,const void *data,int len)
IGNORE(ProgramParameteri,U p,U key,int v)
void glReadPixels(int x,int y,int w,int h,U fmt,U type,void *out){
    long n=pixels(w,h,fmt,type),got=0;
    if(out&&!bound[0x88eb]&&n>0){
        char *real=ask(&got,"pixels %d %d %d %d %u %u",x,y,w,h,fmt,type);
        if(real&&got==n)__builtin_memcpy(out,real,n);
        free(real);
        if(real&&got==n)return;
    }
    TRACE("readback returns black");
    // A bound pixel pack buffer turns the pointer into an offset.
    if(out&&!bound[0x88eb]&&n>0)__builtin_memset(out,0,n);
}
void glFramebufferTexture2D(U a,U b,U c,U d,int e){changed(a);LOG("FramebufferTexture2D %u %u %u %u %d",a,b,c,d,e);}
void glFramebufferRenderbuffer(U a,U b,U c,U d){changed(a);LOG("FramebufferRenderbuffer %u %u %u %u",a,b,c,d);}
void glRenderbufferStorage(U a,U b,int c,int d){LOG("RenderbufferStorage %u %u %d %d",a,b,c,d);}
void glVertexAttribPointer(U a,int b,U c,B d,int e,const void *p){
    if(full())return;
    if(!array&&a<ATTRIBUTES){
        struct attribute *own=&attributes[a];
        own->own=!bound[0x8892];
        if(own->own){
            own->data=p;own->size=b;own->type=c;own->normalized=d;own->stride=e?e:b*width_of(c);
            return;
        }
    }
    LOG("VertexAttribPointer %u %d %u %u %d %lu",a,b,c,d,e,(unsigned long)p);}
void glVertexAttribIPointer(U a,int b,U c,int e,const void *p){LOG("VertexAttribIPointer %u %d %u %d %lu",a,b,c,e,(unsigned long)p);}
void glVertexAttribDivisor(U a,U b){LOG("VertexAttribDivisor %u %u",a,b);}
IGNORE(BindBufferBase,U a,U b,U c)
static unsigned char fences[64];
static unsigned fence_id;
void *glFenceSync(U condition,U flags){
    TRACE("fence");
    return &fences[fence_id++%64];
}
U glClientWaitSync(void *sync,U flags,unsigned long long timeout){return 0x911a;}
void glGetSynciv(void *sync,U param,int size,int *length,int *value){
    if(length)*length=size>0;
    if(size>0&&value)*value=0x9119;
}
IGNORE(WaitSync,void *sync,U flags,unsigned long long timeout)
IGNORE(DeleteSync,void *sync)
void glInvalidateFramebuffer(U target,int count,const U *attachments){TRACE("invalidate framebuffer");}
IGNORE(DiscardFramebufferEXT,U target,int count,const U *attachments)
IGNORE(ReleaseShaderCompiler,void)
IGNORE(InvalidateSubFramebuffer,U target,int count,const U *attachments,int x,int y,int w,int h)
U glCheckFramebufferStatus(U a){
    U id=a==0x8ca8?read_from:drawn;
    if(!id)return 0x8cd5;
    U *status=&framebuffers[id%1024].status;
    if(framebuffers[id%1024].id!=id)*status=0;
    framebuffers[id%1024].id=id;
    if(!*status){
        char *real=ask(0,"framebuffer %u",a);
        if(!real||sscanf(real,"%u",status)!=1||!*status)*status=0x8cd5;
        free(real);
    }
    return *status;
}
