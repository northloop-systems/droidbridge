package ddb.runtime;

import ddb.testing.Check;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

final class QuestionsTest {
    private static Path folder(String name) throws IOException { return Files.createTempDirectory(Path.of(System.getProperty("ddb.testData")), name); }

    static void theNewestIsAskedFirst() throws IOException {
        Path out = folder("out"), in = folder("in");
        Questions questions = new Questions(out, in);
        List<String> answers = java.util.Collections.synchronizedList(new ArrayList<>());
        int first = questions.ask("Title", List.of("Yes", "No"), List.of("text\0", "", "link", "https://a.example"), button -> answers.add("first " + button));
        Check.equal(first + "\0Title\0002\0Yes\0No\0text \0\0link\0https://a.example\0", Files.readString(out.resolve("question")));
        int second = questions.ask("Other", List.of(), List.of(), button -> answers.add("second " + button));
        Check.equal(second + "\0Other\0000\0", Files.readString(out.resolve("question")));
        Files.writeString(in.resolve("answer"), second + " -1\n");
        Check.await(() -> answers.contains("second -1"), "it was answered");
        Check.await(() -> asks(out, first), "the first is asked again");
        questions.withdraw(second);
        questions.withdraw(first);
        Check.equal("", Files.readString(out.resolve("question")));
        Files.writeString(in.resolve("answer"), first + " 0\n");
        questions.take();
        Check.equal(List.of("second -1"), answers);
    }
    private static boolean asks(Path out, int number) {
        try {
            return Files.readString(out.resolve("question")).startsWith(number + "\0");
        } catch (IOException failure) {
            throw new AssertionError(failure);
        }
    }

    static void otherAnswersDoNotCount() throws IOException {
        Path in = folder("in");
        Questions questions = new Questions(folder("out"), in);
        questions.take();
        for (String none : new String[] {"", "5", "99 1"}) {
            Files.writeString(in.resolve("answer"), none);
            questions.take();
        }
        Files.writeString(in.resolve("answer"), "a b");
        Check.fails(NumberFormatException.class, "", questions::take);
    }
}
