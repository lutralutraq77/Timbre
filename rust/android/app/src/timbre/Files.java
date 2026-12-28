package timbre;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract;
import android.provider.DocumentsContract.Document;
import android.provider.OpenableColumns;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.function.Consumer;
import org.json.JSONException;
import org.json.JSONObject;

/** Lets the user choose files with Android's own windows, and hands them to the core as open files. */
final class Files {
    private static final int FIRST = 100;
    /** Files in one go, as in today's app */
    private static final int MOST = 2000;
    private final Activity activity;
    private final ExecutorService work;
    /** What waits for the user to choose. Android shows one such window at a time. */
    private Consumer<Intent> waiting;

    Files(Activity activity, ExecutorService work) { this.activity = activity; this.work = work; }

    /** Runs on a thread of `work`. True if this was a question about files; the answer comes later. */
    boolean ask(String name, String about, Consumer<String> answer) {
        try {
            switch (name) {
                case "import": bring(new JSONObject(about), answer); return true;
                case "saveAudio": save(new JSONObject(about), answer); return true;
                case "exportLibrary": export(new JSONObject(about), answer); return true;
                case "copyLibrary": write("application/zip", "Timbre library copy.zip", answer, Core::copyLibrary); return true;
                default: return false;
            }
        } catch (JSONException e) { answer.accept("!Timbre didn't understand itself: " + e.getMessage()); return true; }
    }

    @SuppressWarnings("deprecation") private void choose(Intent window, Consumer<String> answer, Consumer<Intent> then) {
        activity.runOnUiThread(() -> {
            if (waiting != null) waiting.accept(null);
            waiting = then;
            try { activity.startActivityForResult(window, FIRST); }
            catch (ActivityNotFoundException e) { waiting = null; answer.accept("!This phone has no app to choose files with."); }
        });
    }

    boolean result(int request, int result, Intent data) {
        if (request != FIRST) return false;
        Consumer<Intent> then = waiting;
        waiting = null;
        if (then != null) work.execute(() -> then.accept(result == Activity.RESULT_OK ? data : null));
        return true;
    }

    private void bring(JSONObject about, Consumer<String> answer) {
        boolean folder = about.optBoolean("folder"), books = about.optBoolean("books");
        Intent window = folder ? new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)
            : new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*").addCategory(Intent.CATEGORY_OPENABLE).putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
                .putExtra(Intent.EXTRA_MIME_TYPES, new String[] {"audio/*", "video/mp4", "application/ogg", "application/octet-stream"});
        choose(window, answer, data -> {
            if (data == null) { answer.accept("=null"); return; }
            Playback.busy(activity);
            List<Uri> files = new ArrayList<>();
            String failed = null;
            int songs = 0, lost = 0;
            try {
                if (folder) walk(data.getData(), DocumentsContract.getTreeDocumentId(data.getData()), 0, files);
                else if (data.getClipData() != null) { ClipData all = data.getClipData(); for (int i = 0; i < all.getItemCount(); i++) files.add(all.getItemAt(i).getUri()); }
                else if (data.getData() != null) files.add(data.getData());
                for (Uri file : files) {
                    if (songs + lost >= MOST) { lost++; continue; }
                    String name = name(file);
                    if (!name.matches("(?i).*\\.(mp3|m4a|m4b|mp4|flac|ogg|opus|wav|aac|webm)")) continue;
                    String one;
                    try (ParcelFileDescriptor open = activity.getContentResolver().openFileDescriptor(file, "r")) { one = Core.importFile(open.detachFd(), name, books); }
                    catch (IOException | RuntimeException e) { one = "!Cannot open " + name; }
                    if (one.startsWith("=")) songs += Integer.parseInt(one.substring(1));
                    else { lost++; failed = one; }
                }
            } catch (IOException | RuntimeException e) { failed = "!" + e.getMessage(); lost++; }
            Core.save();
            answer.accept(songs == 0 && failed != null ? failed : "=[" + songs + "," + lost + "]");
        });
    }

    private void walk(Uri root, String id, int depth, List<Uri> found) throws IOException {
        if (depth > 32) throw new IOException("Folder is too large");
        String[] columns = {Document.COLUMN_DOCUMENT_ID, Document.COLUMN_MIME_TYPE};
        try (Cursor rows = activity.getContentResolver().query(DocumentsContract.buildChildDocumentsUriUsingTree(root, id), columns, null, null, null)) {
            while (rows != null && rows.moveToNext()) {
                if (Document.MIME_TYPE_DIR.equals(rows.getString(1))) walk(root, rows.getString(0), depth + 1, found);
                else if (found.size() >= 10000) throw new IOException("Folder is too large");
                else found.add(DocumentsContract.buildDocumentUriUsingTree(root, rows.getString(0)));
            }
        }
    }

    private String name(Uri file) {
        try (Cursor row = activity.getContentResolver().query(file, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (row != null && row.moveToFirst() && row.getString(0) != null) return row.getString(0);
        } catch (RuntimeException ignored) { }
        String last = file.getLastPathSegment();
        return last == null ? "" : last.substring(last.lastIndexOf('/') + 1);
    }

    private void save(JSONObject about, Consumer<String> answer) throws JSONException {
        String song = about.getJSONObject("song").toString(), format = about.getString("format");
        Playback.busy(activity);
        String name = Core.exportName(song, format);
        if (name.startsWith("!")) { answer.accept(name); return; }
        write("audio/*", text(name), answer, file -> Core.exportSong(file, song, format));
    }

    private void export(JSONObject about, Consumer<String> answer) throws JSONException {
        String ids = about.getJSONArray("ids").toString(), format = about.getString("format");
        write("application/zip", "Timbre library.zip", answer, file -> Core.exportLibrary(file, ids, format));
    }

    private static String text(String json) {
        try { return new org.json.JSONArray("[" + json.substring(1) + "]").getString(0); } catch (JSONException e) { return "song"; }
    }

    private interface Writer { String write(int file); }

    private void write(String kind, String name, Consumer<String> answer, Writer writer) {
        choose(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType(kind).putExtra(Intent.EXTRA_TITLE, name), answer, data -> {
            if (data == null || data.getData() == null) { answer.accept("=false"); return; }
            Playback.busy(activity);
            String done;
            try (ParcelFileDescriptor open = activity.getContentResolver().openFileDescriptor(data.getData(), "wt")) { done = writer.write(open.detachFd()); }
            catch (IOException | RuntimeException e) { done = "!Could not save " + name; }
            // Half a file is of no use to anyone
            if (done.startsWith("!")) try { DocumentsContract.deleteDocument(activity.getContentResolver(), data.getData()); } catch (IOException | RuntimeException ignored) { }
            answer.accept(done.startsWith("!") ? done : "=true");
        });
    }
}
