package org.xmlpull.v1;

public class XmlPullParserException extends Exception {
    private static final long serialVersionUID = 1L;

    protected Throwable detail;
    protected int row = -1;
    protected int column = -1;

    public XmlPullParserException(String message) { super(message); }
    public XmlPullParserException(String message, XmlPullParser parser, Throwable cause) {
        super(message + (parser == null ? "" : " (" + parser.getPositionDescription() + ")"), cause);
        detail = cause;
        if (parser != null) {
            row = parser.getLineNumber();
            column = parser.getColumnNumber();
        }
    }

    public Throwable getDetail() { return detail; }
    public int getLineNumber() { return row; }
    public int getColumnNumber() { return column; }
}
