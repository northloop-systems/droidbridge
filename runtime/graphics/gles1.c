// Android's `libGLESv1_CM.so`, from before shaders. Many apps are linked to it and never
// use it, so its functions exist. eglCreateContext refuses to start this version, so none
// of them has to do anything. What it shares with version 2 comes from there.
extern int dprintf(int, const char *, ...);
static int missing(const char *name) {
    static int said;
    if (!__atomic_exchange_n(&said, 1, __ATOMIC_RELAXED)) dprintf(2, "OpenGL ES 1 is not supported, and the app uses gl%s\n", name);
    return 0;
}
#define F(name) int gl##name(void) { return missing(#name); }
#define X(name) F(name##x) F(name##xOES)
#define FX(name) F(name##f) X(name)
#define FXV(name) FX(name) F(name##fv) F(name##xv) F(name##xvOES)
F(ClientActiveTexture) F(ColorPointer) F(NormalPointer) F(TexCoordPointer) F(VertexPointer) F(EnableClientState) F(DisableClientState)
F(LoadIdentity) F(MatrixMode) F(PushMatrix) F(PopMatrix) F(ShadeModel) F(LogicOp) F(PointSizePointerOES)
F(Color4f) F(Color4ub) X(Color4) F(Normal3f) X(Normal3) F(MultiTexCoord4f) X(MultiTexCoord4)
F(LoadMatrixf) X(LoadMatrix) F(MultMatrixf) X(MultMatrix) FX(Rotate) FX(Scale) FX(Translate) FX(Frustum) FX(Ortho)
FXV(Fog) FXV(Light) FXV(LightModel) FXV(Material) FXV(TexEnv) FXV(PointParameter) FX(AlphaFunc) F(PointSize) X(PointSize)
F(TexEnvi) F(TexEnviv) F(ClipPlanef) X(ClipPlane) F(ClipPlanefOES) F(GetClipPlanef) X(GetClipPlane) F(GetClipPlanefOES)
F(GetLightfv) F(GetLightxv) F(GetMaterialfv) F(GetMaterialxv) F(GetTexEnvfv) F(GetTexEnviv) F(GetTexEnvxv) F(GetPointerv) F(GetFixedv) F(GetTexParameterxv)
X(ClearColor) X(ClearDepth) X(DepthRange) X(LineWidth) X(PolygonOffset) X(SampleCoverage) X(TexParameter) F(TexParameterxv) F(FrustumfOES) F(OrthofOES)
F(DrawTexfOES) F(DrawTexfvOES) F(DrawTexiOES) F(DrawTexivOES) F(DrawTexsOES) F(DrawTexsvOES) F(DrawTexxOES) F(DrawTexxvOES)
F(CurrentPaletteMatrixOES) F(LoadPaletteFromModelViewMatrixOES) F(MatrixIndexPointerOES) F(WeightPointerOES) F(QueryMatrixxOES)
F(BlendEquationOES) F(BlendEquationSeparateOES) F(BlendFuncSeparateOES)
F(IsRenderbufferOES) F(BindRenderbufferOES) F(DeleteRenderbuffersOES) F(GenRenderbuffersOES) F(RenderbufferStorageOES) F(GetRenderbufferParameterivOES)
F(IsFramebufferOES) F(BindFramebufferOES) F(DeleteFramebuffersOES) F(GenFramebuffersOES) F(CheckFramebufferStatusOES) F(GenerateMipmapOES)
F(FramebufferRenderbufferOES) F(FramebufferTexture2DOES) F(GetFramebufferAttachmentParameterivOES)
F(TexGenfOES) F(TexGenfvOES) F(TexGeniOES) F(TexGenivOES) F(TexGenxOES) F(TexGenxvOES) F(GetTexGenfvOES) F(GetTexGenivOES) F(GetTexGenxvOES)
