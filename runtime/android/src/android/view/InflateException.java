package android.view;

public class InflateException extends RuntimeException {
    private static final long serialVersionUID = 1L;

    public InflateException() { }
    public InflateException(String message) { super(message); }
    public InflateException(Throwable cause) { super(cause); }
    public InflateException(String message, Throwable cause) { super(message, cause); }
}
