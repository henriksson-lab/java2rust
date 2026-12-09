import java.util.ConcurrentModificationException;
import java.util.List;

import org.apache.commons.text.diff.CommandVisitor;
import org.apache.commons.text.diff.DeleteCommand;
import org.apache.commons.text.diff.EditCommand;
import org.apache.commons.text.diff.EditScript;
import org.apache.commons.text.diff.InsertCommand;
import org.apache.commons.text.diff.KeepCommand;
import org.apache.commons.text.diff.ReplacementsFinder;
import org.apache.commons.text.diff.ReplacementsHandler;
import org.apache.commons.text.diff.StringsComparator;

public final class CommonsTextDiffOracle {
    private static final String[] INPUTS = {
        "", "a", "b", "ab", "ba", "aaa", "aba", "aabbaa", "abab", "baba", "kitten", "sitting",
        "\u00e9", "e\u0301", "\ud83d\ude00", "\ud83d\ude01", "\ud83d", "\ude00"
    };

    private static final class Units implements CommandVisitor<Character> {
        private String trace = "";

        @Override public void visitKeepCommand(Character value) {
            trace += "K" + (int) value.charValue() + ",";
        }

        @Override public void visitInsertCommand(Character value) {
            trace += "I" + (int) value.charValue() + ",";
        }

        @Override public void visitDeleteCommand(Character value) {
            trace += "D" + (int) value.charValue() + ",";
        }
    }

    private static final class Token {
    }

    private static final class Tokens implements CommandVisitor<Token> {
        private final Token original;
        private final IllegalStateException failure;
        private String trace = "";

        Tokens(Token original, IllegalStateException failure) {
            this.original = original;
            this.failure = failure;
        }

        @Override public void visitKeepCommand(Token value) {
            trace += "K" + (value == original) + ",";
        }

        @Override public void visitInsertCommand(Token value) {
            trace += "I" + (value == null) + ",";
            if (failure != null) {
                throw failure;
            }
        }

        @Override public void visitDeleteCommand(Token value) {
            trace += "D" + (value == original) + ",";
        }
    }

    private static final class Appending implements CommandVisitor<Token> {
        private final EditScript<Token> script;
        private final IllegalStateException failure;

        Appending(EditScript<Token> script, IllegalStateException failure) {
            this.script = script;
            this.failure = failure;
        }

        @Override public void visitKeepCommand(Token value) {
            script.append(new DeleteCommand<>(value));
            if (failure != null) {
                throw failure;
            }
        }

        @Override public void visitInsertCommand(Token value) {
        }

        @Override public void visitDeleteCommand(Token value) {
        }
    }

    private static final class Replacements implements ReplacementsHandler<Token> {
        private final Token original;
        private final IllegalStateException failure;
        private List<Token> deletions;
        private List<Token> insertions;
        private boolean failNext;
        private int calls;
        private String trace = "";

        Replacements(Token original, IllegalStateException failure) {
            this.original = original;
            this.failure = failure;
        }

        @Override public void handleReplacement(int skipped, List<Token> deleted, List<Token> inserted) {
            calls++;
            trace += skipped + ":" + deleted.size() + ":" + inserted.size()
                    + ":" + (calls == 1 || (deletions == deleted && insertions == inserted))
                    + ":" + (deleted.isEmpty() || deleted.get(0) == original) + ",";
            deletions = deleted;
            insertions = inserted;
            if (failNext) {
                failNext = false;
                throw failure;
            }
        }

        String pending() {
            return deletions.size() + "," + insertions.size();
        }
    }

    private static String script(EditScript<Character> script) {
        Units observer = new Units();
        script.visit(observer);
        return script.getLCSLength() + ";" + script.getModifications() + ";" + observer.trace;
    }

    private static void compare() {
        for (int i = 0; i < INPUTS.length; i++) {
            for (int j = 0; j < INPUTS.length; j++) {
                StringsComparator comparator = new StringsComparator(INPUTS[i], INPUTS[j]);
                EditScript<Character> first = comparator.getScript();
                EditScript<Character> second = comparator.getScript();
                System.out.println("pair/" + i + "/" + j + "=" + script(first)
                        + "|" + script(second) + "|" + (first == second));
            }
        }
        try {
            new StringsComparator(null, "a");
        } catch (NullPointerException expected) {
            System.out.println("null/left=NPE");
        }
        try {
            new StringsComparator("a", null);
        } catch (NullPointerException expected) {
            System.out.println("null/right=NPE");
        }
    }

    private static void commands() {
        Token token = new Token();
        IllegalStateException sentinel = new IllegalStateException("visitor");
        EditScript<Token> script = new EditScript<>();
        KeepCommand<Token> keep = new KeepCommand<>(token);
        InsertCommand<Token> insert = new InsertCommand<>(null);
        DeleteCommand<Token> delete = new DeleteCommand<>(token);
        EditCommand<Token> command = delete;
        Tokens observer = new Tokens(token, null);
        command.accept(observer);
        script.append(keep);
        script.append(insert);
        script.append(delete);
        script.visit(observer);
        System.out.println("commands=" + script.getLCSLength() + ";" + script.getModifications()
                + ";" + observer.trace);

        Tokens throwing = new Tokens(token, sentinel);
        try {
            script.visit(throwing);
        } catch (IllegalStateException failure) {
            System.out.println("commands/throw=" + (failure == sentinel) + ";" + throwing.trace);
        }
        try {
            script.visit(null);
        } catch (NullPointerException expected) {
            System.out.println("commands/null-visitor=NPE");
        }
    }

    private static void scriptBoundaries() {
        Token token = new Token();
        EditScript<Token> nullable = new EditScript<>();
        nullable.visit(null);
        nullable.append((KeepCommand<Token>) null);
        nullable.append((InsertCommand<Token>) null);
        nullable.append((DeleteCommand<Token>) null);
        Tokens visitor = new Tokens(token, null);
        try {
            nullable.visit(visitor);
        } catch (NullPointerException expected) {
            System.out.println("commands/null-command=" + nullable.getLCSLength() + ";"
                    + nullable.getModifications() + ";" + visitor.trace);
        }

        EditScript<Token> live = new EditScript<>();
        live.append(new KeepCommand<>(token));
        try {
            live.visit(new Appending(live, null));
        } catch (ConcurrentModificationException expected) {
            System.out.println("commands/append-during-visit=CME;" + live.getModifications());
        }
        IllegalStateException sentinel = new IllegalStateException("mutating visitor");
        try {
            live.visit(new Appending(live, sentinel));
        } catch (IllegalStateException failure) {
            System.out.println("commands/append-and-throw=" + (failure == sentinel)
                    + ";" + live.getModifications());
        }
    }

    private static void replacements() {
        Token token = new Token();
        IllegalStateException sentinel = new IllegalStateException("replacement");
        Replacements callback = new Replacements(token, sentinel);
        ReplacementsFinder<Token> finder = new ReplacementsFinder<>(callback);
        EditScript<Token> script = new EditScript<>();
        script.append(new KeepCommand<>(token));
        script.append(new DeleteCommand<>(token));
        script.append(new InsertCommand<>(null));
        script.append(new KeepCommand<>(token));
        script.visit(finder);
        System.out.println("replacements/clear=" + callback.trace + ";" + callback.pending());

        callback.deletions.add(token);
        callback.failNext = true;
        finder.visitDeleteCommand(token);
        finder.visitInsertCommand(token);
        try {
            finder.visitKeepCommand(token);
        } catch (IllegalStateException failure) {
            System.out.println("replacements/throw=" + (failure == sentinel) + ";" + callback.pending());
        }

        finder.visitKeepCommand(token);
        System.out.println("replacements/retry=" + callback.trace + ";" + callback.pending());
        EditScript<Token> trailing = new EditScript<>();
        trailing.append(new InsertCommand<>(token));
        trailing.visit(finder);
        System.out.println("replacements/trailing=" + callback.calls + ";" + callback.pending());
        finder.visitKeepCommand(null);
        System.out.println("replacements/next-keep=" + callback.trace + ";" + callback.pending());
    }

    public static void main(String[] args) {
        compare();
        commands();
        scriptBoundaries();
        replacements();
    }
}
