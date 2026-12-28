#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cc -std=c11 -I"$here" -x c - -o "$work/triangle" <<'C'
#include "capture.c"
int main(void) {
    U texture;
    unsigned char block[16]={0};
    glGenTextures(1,&texture);
    glBindTexture(0x0de1,texture);
    glTexStorage2D(0x0de1,1,0x9278,4,4);
    glCompressedTexSubImage2D(0x0de1,0,0,0,4,4,0x9278,sizeof block,block);
    U buffer;
    glGenBuffers(1,&buffer);
    glBindBuffer(0x8f37,buffer);
    glBufferData(0x8f37,128,0,0x88e8);
    unsigned char *p=glMapBufferRange(0x8f37,8,96,0x36);
    if(!p)return 1;
    p[2]=0xab;p[3]=0xcd;
    U second;
    glGenBuffers(1,&second);
    glBindBuffer(0x8f37,second);
    glBufferData(0x8f37,16,0,0x88e8);
    unsigned char *q=glMapBufferRange(0x8f37,0,2,2);
    if(!q||q==p)return 1;
    q[0]=0x12;q[1]=0x34;
    glBindBuffer(0x8f37,buffer);
    glFlushMappedBufferRange(0x8f37,2,2);
    if(!glUnmapBuffer(0x8f37))return 1;
    glBindBuffer(0x8f37,second);
    if(!glUnmapBuffer(0x8f37))return 1;
    const char *vs="#version 300 es\n"
        "void main(){vec2 v[3]=vec2[3](vec2(-1,-1),vec2(1,-1),vec2(0,1));"
        "gl_Position=vec4(v[gl_VertexID],0,1);}";
    const char *fs="#version 300 es\nprecision highp float;"
        "out vec4 c;void main(){c=vec4(1,0,0,1);}";
    U v=glCreateShader(0x8b31), f=glCreateShader(0x8b30);
    glShaderSource(v,1,&vs,0); glCompileShader(v);
    glShaderSource(f,1,&fs,0); glCompileShader(f);
    U program=glCreateProgram();
    glAttachShader(program,v); glAttachShader(program,f);
    glLinkProgram(program); glUseProgram(program);
    glViewport(0,0,64,64); glClearColor(0,0,1,1);
    glClear(0x4000); glDrawArrays(4,0,3);
}
C
"$work/triangle" 2>"$work/log"
grep -Fxq 'DGL glBufferSubData 36663 10 2 xabcd' "$work/log"
grep -Fxq 'DGL glBufferSubData 36663 0 2 x1234' "$work/log"
grep -Fxq 'DGL glCompressedTexSubImage2D 3553 0 0 0 4 4 37496 16 x00000000000000000000000000000000' "$work/log"
bash "$here/replay-capture.sh" "$work/log" "$work/frame.ppm"
python3 -I - "$work/frame.ppm" <<'PY'
from pathlib import Path
import sys
header, size, depth, image = Path(sys.argv[1]).read_bytes().split(b'\n', 3)
assert (header, size, depth, len(image)) == (b'P6', b'64 64', b'255', 12288)
assert image[:3] == bytes((0, 0, 255))
assert image[6240:6243] == bytes((255, 0, 0))
assert image[-192:-189] == bytes((255, 0, 0))
PY
