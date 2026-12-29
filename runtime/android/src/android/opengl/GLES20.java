package android.opengl;

import ddb.runtime.Gl;
import java.nio.IntBuffer;
import java.nio.charset.StandardCharsets;

/** What Java has in a more comfortable way than C. The build adds the rest. */
public class GLES20 {
    private static final int INFO_LOG_LENGTH = 0x8B84;
    private static final int SHADER_SOURCE_LENGTH = 0x8B88;
    private static final int LONGEST_NAME = 256;

    public static void glShaderSource(int shader, String text) {
        byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        Gl.shaderSource(shader, bytes);
    }

    private static String text(String what, String read, int of, int lengthName) {
        int[] length = new int[1];
        Gl.call(what, "(II[II)V", new Object[] {of, lengthName, length, 0});
        if (length[0] <= 0) return "";
        byte[] text = new byte[length[0]];
        Gl.call(read, "(II[II[BI)V", new Object[] {of, text.length, length, 0, text, 0});
        return new String(text, 0, Math.max(0, Math.min(length[0], text.length)), StandardCharsets.UTF_8);
    }
    public static String glGetShaderInfoLog(int shader) { return text("glGetShaderiv", "glGetShaderInfoLog", shader, INFO_LOG_LENGTH); }
    public static String glGetProgramInfoLog(int program) { return text("glGetProgramiv", "glGetProgramInfoLog", program, INFO_LOG_LENGTH); }
    public static String glGetShaderSource(int shader) { return text("glGetShaderiv", "glGetShaderSource", shader, SHADER_SOURCE_LENGTH); }

    private static String active(String name, int program, int index, int[] size, int sizeAt, int[] type, int typeAt) {
        int[] length = new int[1];
        byte[] text = new byte[LONGEST_NAME];
        Gl.call(name, "(III[II[II[II[BI)V", new Object[] {program, index, text.length, length, 0, size, sizeAt, type, typeAt, text, 0});
        return new String(text, 0, Math.max(0, Math.min(length[0], text.length)), StandardCharsets.UTF_8);
    }
    private static String active(String name, int program, int index, IntBuffer size, IntBuffer type) {
        int[] count = new int[1];
        int[] kind = new int[1];
        String found = active(name, program, index, count, 0, kind, 0);
        size.put(size.position(), count[0]);
        type.put(type.position(), kind[0]);
        return found;
    }
    public static String glGetActiveAttrib(int program, int index, int[] size, int sizeAt, int[] type, int typeAt) {
        return active("glGetActiveAttrib", program, index, size, sizeAt, type, typeAt);
    }
    public static String glGetActiveAttrib(int program, int index, IntBuffer size, IntBuffer type) { return active("glGetActiveAttrib", program, index, size, type); }
    public static String glGetActiveUniform(int program, int index, int[] size, int sizeAt, int[] type, int typeAt) {
        return active("glGetActiveUniform", program, index, size, sizeAt, type, typeAt);
    }
    public static String glGetActiveUniform(int program, int index, IntBuffer size, IntBuffer type) { return active("glGetActiveUniform", program, index, size, type); }
}
