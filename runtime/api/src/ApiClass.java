import java.util.List;

/** A class of the list. Names and types are as in a class file. */
record ApiClass(String name, int access, String above, List<String> interfaces, List<Member> methods, List<Member> fields) {
    /** A method, or a field. A constant has a value. */
    record Member(String name, String type, int access, Object value) { }
}
