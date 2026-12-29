package ddb.runtime;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;
import java.util.function.IntConsumer;

/**
 * What the app asks the user in its dialogs. The launcher shows the newest one on the desktop, and
 * says which button was pressed.
 *
 * <p>The question is a file of texts with a zero after each: number, title, how many buttons, the
 * buttons, and then in turns a piece of text and where it links to. The answer is a line with the
 * question's number and the button's, or -1 when the window was closed.
 */
public final class Questions {
    private static final int PAUSE_MILLIS = 50;
    private static final Questions OWN = new Questions(Paths.get("/out"), Paths.get("/answers"));

    private static final class Question {
        final int number;
        final String text;
        final IntConsumer answered;
        Question(int number, String text, IntConsumer answered) {
            this.number = number;
            this.text = text;
            this.answered = answered;
        }
    }

    private final Path questions;
    private final Path answers;
    private final List<Question> open = new ArrayList<>();
    private int last;
    private Thread reader;

    Questions(Path questions, Path answers) {
        this.questions = questions;
        this.answers = answers;
    }
    public static Questions own() { return OWN; }

    /** {@code pieces} are texts and links in turns. The answer comes on another thread. */
    public synchronized int ask(String title, List<String> buttons, List<String> pieces, IntConsumer answered) {
        StringBuilder all = new StringBuilder();
        int number = ++last;
        put(all, String.valueOf(number));
        put(all, title);
        put(all, String.valueOf(buttons.size()));
        for (String each : buttons) put(all, each);
        for (String each : pieces) put(all, each);
        open.add(new Question(number, all.toString(), answered));
        write();
        if (reader == null) {
            reader = new Thread(this::read, "ddb-questions");
            reader.setDaemon(true);
            reader.start();
        }
        return number;
    }
    private static void put(StringBuilder all, String text) { all.append(text.replace('\0', ' ')).append('\0'); }

    /** The question need not be answered any more. */
    public synchronized void withdraw(int number) { if (open.removeIf(each -> each.number == number)) write(); }

    private void write() {
        Path file = questions.resolve("question"), next = questions.resolve("question.new");
        try {
            Files.write(next, (open.isEmpty() ? "" : open.get(open.size() - 1).text).getBytes(StandardCharsets.UTF_8));
            Files.move(next, file, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
        } catch (IOException error) {
            System.err.println("DDB cannot ask the user: " + error);
        }
    }

    private void read() {
        while (true) {
            try {
                Thread.sleep(PAUSE_MILLIS);
                take();
            } catch (InterruptedException stop) {
                return;
            } catch (IOException | NumberFormatException wrong) {
                System.err.println("DDB cannot read the user's answer: " + wrong);
                return;
            }
        }
    }
    /** Take the answer to an open question, if there is one. */
    void take() throws IOException {
        String[] answer;
        try {
            answer = new String(Files.readAllBytes(answers.resolve("answer")), StandardCharsets.UTF_8).trim().split(" ", 2);
        } catch (NoSuchFileException none) {
            return;
        }
        if (answer.length != 2) return;
        int number = Integer.parseInt(answer[0]), button = Integer.parseInt(answer[1]);
        Question found = null;
        synchronized (this) {
            for (Question each : open) if (each.number == number) found = each;
            if (found == null) return;
            withdraw(number);
        }
        found.answered.accept(button);
    }
}
