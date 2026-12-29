extern long write(int,const void*,unsigned long);
// Diagnostic GLES command capture for the bounded ARM64 boot probe.
extern int dprintf(int,const char*,...);
extern unsigned long strlen(const char*);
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
/// Called by the EGL library when a frame is complete.
void ddb_gl_swap(void){if(streaming()){say("DGL swap\n");flush();}}
/// Called by the EGL library when the app has chosen another size for its frames.
void ddb_gl_size(int width,int height){if(streaming()){say("DGL size %d %d\n",width,height);flush();}}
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
static long pixels(int w,int h,unsigned fmt,unsigned type){
    if(w<=0||h<=0||w>4096||h>4096)return -1;
    long n=(long)w*h;
    if(type==0x8363||type==0x8033||type==0x8034)return n*2;
    int channels=fmt==0x1908?4:fmt==0x1907?3:fmt==0x8227?2:fmt==0x1903||fmt==0x1906?1:0;
    if(type==0x140b)return n*channels*2;
    if(type==0x1406)return n*channels*4;
    if(!channels||type!=0x1401)return -1;
    return n*channels;
}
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
    default:*v=0;
    }
}
void glGetFloatv(unsigned n,float *v){if(v)*v=1;}
void glGetBooleanv(unsigned n,unsigned char *v){if(v)*v=0;}
void glFlush(void){}
void glFinish(void){}
#define IGNORE(name,...) void gl##name(__VA_ARGS__){}
typedef unsigned U;
typedef unsigned char B;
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
void glPixelStorei(U a,int b){LOG("PixelStorei %d %d",a,b);}
void glViewport(int a,int b,int c,int d){LOG("Viewport %d %d %d %d",a,b,c,d);}
void glScissor(int a,int b,int c,int d){LOG("Scissor %d %d %d %d",a,b,c,d);}
void glActiveTexture(U a){LOG("ActiveTexture %d",a);}
void glBindTexture(U a,U b){LOG("BindTexture %d %d",a,b);}
static U bound[65536];
void glBindBuffer(U a,U b){if(a<65536)bound[a]=b;LOG("BindBuffer %d %d",a,b);}
void glBindFramebuffer(U a,U b){LOG("BindFramebuffer %d %d",a,b);}
void glBindRenderbuffer(U a,U b){LOG("BindRenderbuffer %u %u",a,b);}
void glBindVertexArray(U a){LOG("BindVertexArray %d",a);}
IGNORE(BindSampler,U a,U b)
void glUseProgram(U a){LOG("UseProgram %d",a);}
void glEnableVertexAttribArray(U a){LOG("EnableVertexAttribArray %d",a);}
void glDisableVertexAttribArray(U a){LOG("DisableVertexAttribArray %d",a);}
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
// Reflect the simple standalone uniforms emitted by Unity's GLES translator.
extern int strcmp(const char*,const char*);
extern int sscanf(const char*,const char*,...);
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
void glDeleteProgram(U p){if(p)forget(p);LOG("DeleteProgram %u",p);}
void glBindAttribLocation(U p,U i,const char *name){if(full())return;say("DGL glBindAttribLocation %u %u ",p,i);blob(name,strlen(name));}
void glLinkProgram(U p){LOG("LinkProgram %d",p);}
IGNORE(ValidateProgram,U p)
void glGetShaderiv(U s,U key,int *v){*v=key==0x8b81;}
void glGetProgramiv(U p,U key,int *v){
    *v=key==0x8b82||key==0x8b83;
    if(key==0x8b87)*v=100;
    if(key==0x8b86)for(int i=0;i<used;i++)if(declarations[i].owner==p)(*v)++;
}
void glGetActiveUniform(U p,U index,int cap,int *len,int *size,U *type,char *name){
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
void glGetProgramInfoLog(U p,int size,int *len,char *out){glGetShaderInfoLog(p,size,len,out);}
int glGetUniformLocation(U p,const char *name){
    static int id;
    if(!name)return -1;
    unsigned len=strlen(name);
    if(len>128)return -1;
    char buf[257];const char *hex="0123456789abcdef";
    for(unsigned i=0;i<len;i++){unsigned char c=name[i];buf[2*i]=hex[c>>4];buf[2*i+1]=hex[c&15];}
    buf[2*len]=0;
    LOG("GetUniformLocation %u x%s %d",p,buf,id);
    return id++;
}
int glGetAttribLocation(U p,const char *name){return -1;}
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
#define INTEGERS(N) \
void glUniform##N##iv(int loc,int count,const int *p){if(full())return;say("DGL glUniform" #N "iv %d %d ",loc,count);blob(p,4L*N*count);} \
void glUniform##N##uiv(int loc,int count,const U *p){if(full())return;say("DGL glUniform" #N "uiv %d %d ",loc,count);blob(p,4L*N*count);}
INTEGERS(1)
INTEGERS(2)
INTEGERS(3)
INTEGERS(4)
void glDrawArrays(U mode,int first,int count){LOG("DrawArrays %u %d %d",mode,first,count);draws++;}
void glDrawElements(U mode,int count,U type,const void *indices){LOG("DrawElements %u %d %u %lu",mode,count,type,(unsigned long)indices);draws++;}
void glDrawArraysInstanced(U mode,int first,int count,int instances){LOG("DrawArraysInstanced %u %d %d %d",mode,first,count,instances);draws++;}
void glDrawElementsInstanced(U mode,int count,U type,const void *indices,int instances){LOG("DrawElementsInstanced %u %d %u %lu %d",mode,count,type,(unsigned long)indices,instances);draws++;}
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
IGNORE(TexStorage3D,U a,int b,U c,int d,int e,int f)
IGNORE(TexImage3D,U a,int b,int c,int d,int e,int f,int g,U h,U i,const void *p)
IGNORE(TexSubImage3D,U a,int b,int c,int d,int e,int f,int g,int h,U i,U j,const void *p)
void glGenerateMipmap(U a){LOG("GenerateMipmap %u",a);}
void glCompressedTexImage2D(U target,int level,U format,int w,int h,int border,int size,const void *data){
    if(full())return;
    say("DGL glCompressedTexImage2D %u %d %u %d %d %d %d ",target,level,format,w,h,border,size);
    blob(data,size);
}
void glCopyTexImage2D(U a,int b,U c,int d,int e,int f,int g,int h){LOG("CopyTexImage2D %u %d %u %d %d %d %d %d",a,b,c,d,e,f,g,h);}
void glCopyTexSubImage2D(U a,int b,int c,int d,int e,int f,int g,int h){LOG("CopyTexSubImage2D %u %d %d %d %d %d %d %d",a,b,c,d,e,f,g,h);}
void glCopyBufferSubData(U a,U b,long c,long d,long e){LOG("CopyBufferSubData %u %u %ld %ld %ld",a,b,c,d,e);}
void glBlitFramebuffer(int a,int b,int c,int d,int e,int f,int g,int h,U i,U j){LOG("BlitFramebuffer %d %d %d %d %d %d %d %d %u %u",a,b,c,d,e,f,g,h,i,j);}
// Not reproduced by the replayer, but logged so a wrong image can be explained.
void glCompressedTexImage3D(U a,int b,U c,int d,int e,int f,int g,int h,const void *p){LOG("CompressedTexImage3D %u",a);}
void glCompressedTexSubImage3D(U a,int b,int c,int d,int e,int f,int g,int h,U i,int j,const void *p){LOG("CompressedTexSubImage3D %u",a);}
void glFramebufferTextureLayer(U a,U b,U c,int d,int e){LOG("FramebufferTextureLayer %u",a);}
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
void glGetActiveAttrib(U p,U index,int cap,int *len,int *size,U *type,char *name){if(len)*len=0;if(cap>0&&name)*name=0;}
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
B glIsVertexArray(U a){return a!=0;}
// No binary formats are advertised, so there is never a binary to exchange.
void glGetProgramBinary(U p,int cap,int *len,U *format,void *out){if(len)*len=0;if(format)*format=0;}
IGNORE(ProgramBinary,U p,U format,const void *data,int len)
IGNORE(ProgramParameteri,U p,U key,int v)
void glReadPixels(int x,int y,int w,int h,U fmt,U type,void *out){
    TRACE("readback returns black");
    long n=pixels(w,h,fmt,type);
    // A bound pixel pack buffer turns the pointer into an offset.
    if(out&&!bound[0x88eb]&&n>0)__builtin_memset(out,0,n);
}
void glFramebufferTexture2D(U a,U b,U c,U d,int e){LOG("FramebufferTexture2D %u %u %u %u %d",a,b,c,d,e);}
void glFramebufferRenderbuffer(U a,U b,U c,U d){LOG("FramebufferRenderbuffer %u %u %u %u",a,b,c,d);}
void glRenderbufferStorage(U a,U b,int c,int d){LOG("RenderbufferStorage %u %u %d %d",a,b,c,d);}
void glVertexAttribPointer(U a,int b,U c,B d,int e,const void *p){if(full())return;LOG("VertexAttribPointer %u %d %u %u %d %lu",a,b,c,d,e,(unsigned long)p);}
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
IGNORE(InvalidateSubFramebuffer,U target,int count,const U *attachments,int x,int y,int w,int h)
U glCheckFramebufferStatus(U a){TRACE("check framebuffer");return 0x8cd5;}
