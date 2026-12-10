package com.herbertcisneros.herbsdownloadmanager;

import android.app.assist.AssistStructure;
import android.content.Intent;
import android.os.CancellationSignal;
import android.service.autofill.AutofillService;
import android.service.autofill.Dataset;
import android.service.autofill.Field;
import android.service.autofill.FillCallback;
import android.service.autofill.FillRequest;
import android.service.autofill.FillResponse;
import android.service.autofill.Presentations;
import android.service.autofill.SaveCallback;
import android.service.autofill.SaveInfo;
import android.service.autofill.SaveRequest;
import android.util.Pair;
import android.view.ViewStructure;
import android.view.autofill.AutofillId;
import android.view.autofill.AutofillValue;
import android.widget.RemoteViews;
import androidx.annotation.RequiresApi;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * AutofillTest's stand-in for the phone's password manager (Bitwarden, Google's…): Android's autofill framework calls
 * it as it calls theirs. It tells the test, by broadcast to the asking app, each fill and save request: the app, the
 * page's web domain, and each field's hints, HTML type and value. It offers one login ("TEST login") for a user name and
 * a password field, and asks Android to offer a save for them.
 *
 * Java, not Kotlin: Android runs it in the test APK's own process, which has no Kotlin library of its own (the test
 * APK leaves it to the app's), and a Kotlin service died there of NoClassDefFoundError on its first request.
 */
@RequiresApi(33)
public class TestPasswordManager extends AutofillService {
    public static final String FILL = "com.herbertcisneros.herbsdownloadmanager.test.FILL";
    public static final String SAVE = "com.herbertcisneros.herbsdownloadmanager.test.SAVE";
    public static final String OFFER = "TEST login";
    /** The login it fills: the-internet.herokuapp.com's practice account, which its sign-in page shows to all. */
    public static final String USER = "tomsmith";
    public static final String PASSWORD = "SuperSecretPassword!";

    private static final class Seen {
        AutofillId id; String line; boolean user; boolean password; String value;
    }

    private String domain;
    private final List<Seen> seen = new ArrayList<>();

    private static String lower(String s) { return s == null ? "" : s.toLowerCase(Locale.ROOT); }

    private void walk(AssistStructure.ViewNode n) {
        if (domain == null && n.getWebDomain() != null && !n.getWebDomain().isEmpty()) domain = n.getWebDomain();
        StringBuilder hints = new StringBuilder();
        boolean hintUser = false, hintPassword = false;
        if (n.getAutofillHints() != null) for (String h : n.getAutofillHints()) {
            String l = lower(h);
            hints.append(l).append(' ');
            if (l.contains("password")) hintPassword = true;
            else if (l.contains("user") || l.contains("email")) hintUser = true;
        }
        ViewStructure.HtmlInfo html = n.getHtmlInfo();
        String type = "", name = "";
        if (html != null && html.getAttributes() != null) for (Pair<String, String> a : html.getAttributes()) {
            String k = lower(a.first), v = lower(a.second);
            if (k.equals("type")) type = v;
            if (k.equals("name") || k.equals("id") || k.equals("autocomplete")) name += v + " ";
        }
        boolean password = type.equals("password") || hintPassword;
        boolean user = !password && (hintUser || (html != null && "input".equals(html.getTag())
            && (type.isEmpty() || type.equals("text") || type.equals("email")) && name.matches("(?s).*(user|login|email).*")));
        String cls = n.getClassName() == null ? "" : n.getClassName();
        if (n.getAutofillId() != null && (html != null || hints.length() > 0 || cls.contains("EditText"))) {
            Seen s = new Seen();
            s.id = n.getAutofillId();
            AutofillValue v = n.getAutofillValue();
            s.value = v != null && v.isText() ? v.getTextValue().toString() : null;
            s.user = user;
            s.password = password;
            s.line = (html != null ? html.getTag() : cls) + " hints=[" + hints.toString().trim() + "] type=" + type
                + " name=" + name.trim() + " value=" + (s.value == null ? "null" : "\"" + s.value + "\"");
            seen.add(s);
        }
        for (int i = 0; i < n.getChildCount(); i++) walk(n.getChildAt(i));
    }

    private void read(AssistStructure structure) {
        domain = null;
        seen.clear();
        for (int w = 0; w < structure.getWindowNodeCount(); w++) walk(structure.getWindowNodeAt(w).getRootViewNode());
    }

    private Seen first(boolean password) {
        for (Seen s : seen) if (password ? s.password : s.user) return s;
        return null;
    }

    private void tell(String action, AssistStructure structure) {
        String app = structure.getActivityComponent().getPackageName();
        ArrayList<String> lines = new ArrayList<>();
        for (Seen s : seen) lines.add(s.line);
        Seen u = first(false), p = first(true);
        sendBroadcast(new Intent(action).setPackage(app).putExtra("package", app).putExtra("domain", domain)
            .putStringArrayListExtra("fields", lines)
            .putExtra("user", u == null ? null : u.value).putExtra("password", p == null ? null : p.value));
    }

    @Override public void onFillRequest(FillRequest request, CancellationSignal cancel, FillCallback callback) {
        List<android.service.autofill.FillContext> contexts = request.getFillContexts();
        AssistStructure structure = contexts.get(contexts.size() - 1).getStructure();
        read(structure);
        tell(FILL, structure);
        Seen u = first(false), p = first(true);
        if (p == null) { callback.onSuccess(null); return; }
        RemoteViews label = new RemoteViews(getPackageName(), android.R.layout.simple_list_item_1);
        label.setTextViewText(android.R.id.text1, OFFER);
        Presentations shown = new Presentations.Builder().setMenuPresentation(label).build();
        Dataset.Builder dataset = new Dataset.Builder();
        if (u != null) dataset.setField(u.id, new Field.Builder().setValue(AutofillValue.forText(USER)).setPresentations(shown).build());
        dataset.setField(p.id, new Field.Builder().setValue(AutofillValue.forText(PASSWORD)).setPresentations(shown).build());
        AutofillId[] ids = u == null ? new AutofillId[] { p.id } : new AutofillId[] { u.id, p.id };
        // No FLAG_SAVE_ON_ALL_VIEWS_INVISIBLE: Bitwarden sets it only in compatibility mode (its docs/AUTOFILL.md), so
        // for the app its save question comes only from the app's own commit when the page signs in.
        callback.onSuccess(new FillResponse.Builder().addDataset(dataset.build())
            .setSaveInfo(new SaveInfo.Builder(SaveInfo.SAVE_DATA_TYPE_USERNAME | SaveInfo.SAVE_DATA_TYPE_PASSWORD, ids).build())
            .build());
    }

    @Override public void onSaveRequest(SaveRequest request, SaveCallback callback) {
        List<android.service.autofill.FillContext> contexts = request.getFillContexts();
        AssistStructure structure = contexts.get(contexts.size() - 1).getStructure();
        read(structure);
        tell(SAVE, structure);
        callback.onSuccess();
    }
}
