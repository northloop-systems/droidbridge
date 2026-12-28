// X11 key symbols as Android key codes, and as the characters they type.
#pragma once
#include <X11/keysym.h>
#include <cstdint>

inline int androidKey(unsigned long s) {
    if(s>=XK_a&&s<=XK_z)return 29+int(s-XK_a);
    if(s>=XK_A&&s<=XK_Z)return 29+int(s-XK_A);
    if(s>=XK_0&&s<=XK_9)return 7+int(s-XK_0);
    if(s>=XK_F1&&s<=XK_F12)return 131+int(s-XK_F1);
    if(s>=XK_KP_0&&s<=XK_KP_9)return 144+int(s-XK_KP_0);
    switch(s){
    case XK_Up:return 19;
    case XK_Down:return 20;
    case XK_Left:return 21;
    case XK_Right:return 22;
    case XK_comma:return 55;
    case XK_period:return 56;
    case XK_Alt_L:return 57;
    case XK_Alt_R:return 58;
    case XK_Shift_L:return 59;
    case XK_Shift_R:return 60;
    case XK_Tab:case XK_ISO_Left_Tab:return 61;
    case XK_space:return 62;
    case XK_Return:return 66;
    case XK_BackSpace:return 67;
    case XK_grave:return 68;
    case XK_minus:return 69;
    case XK_equal:return 70;
    case XK_bracketleft:return 71;
    case XK_bracketright:return 72;
    case XK_backslash:return 73;
    case XK_semicolon:return 74;
    case XK_apostrophe:return 75;
    case XK_slash:return 76;
    case XK_Page_Up:return 92;
    case XK_Page_Down:return 93;
    case XK_Escape:return 111;
    case XK_Delete:return 112;
    case XK_Control_L:return 113;
    case XK_Control_R:return 114;
    case XK_Caps_Lock:return 115;
    case XK_Home:return 122;
    case XK_End:return 123;
    case XK_Insert:return 124;
    case XK_KP_Divide:return 154;
    case XK_KP_Multiply:return 155;
    case XK_KP_Subtract:return 156;
    case XK_KP_Add:return 157;
    case XK_KP_Decimal:return 158;
    case XK_KP_Enter:return 160;
    // The number pad without Num Lock.
    case XK_KP_Up:return 19;
    case XK_KP_Down:return 20;
    case XK_KP_Left:return 21;
    case XK_KP_Right:return 22;
    case XK_KP_Home:return 122;
    case XK_KP_End:return 123;
    case XK_KP_Page_Up:return 92;
    case XK_KP_Page_Down:return 93;
    case XK_KP_Insert:return 124;
    case XK_KP_Delete:return 112;
    }
    return 0;
}
/// Latin-1 and directly encoded Unicode symbols; 0 for everything else.
inline uint32_t typedCharacter(unsigned long s) {
    if((s>=0x20&&s<=0x7e)||(s>=0xa0&&s<=0xff))return uint32_t(s);
    if((s&0xff000000)==0x01000000)return uint32_t(s&0xffffff);
    if(s>=XK_KP_0&&s<=XK_KP_9)return '0'+uint32_t(s-XK_KP_0);
    switch(s){
    case XK_KP_Divide:return '/';
    case XK_KP_Multiply:return '*';
    case XK_KP_Subtract:return '-';
    case XK_KP_Add:return '+';
    case XK_KP_Decimal:return '.';
    case XK_EuroSign:return 0x20ac;
    case XK_Return:case XK_KP_Enter:return '\n';
    }
    return 0;
}
