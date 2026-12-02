package org.herbsdownloadmanager.spike;

import android.app.Activity;
import android.os.Bundle;
import android.util.Log;
import org.json.JSONObject;
import org.mozilla.geckoview.*;

/** Spike: uBlock Origin (Mozilla-signed xpi from its release) plus our scanning extension, logging to "HDMSCAN". */
public class MainActivity extends Activity {
    static final String TAG = "HDMSCAN";
    static GeckoRuntime runtime;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        GeckoView view = new GeckoView(this);
        setContentView(view);
        if (runtime == null) runtime = GeckoRuntime.create(this);
        WebExtensionController controller = runtime.getWebExtensionController();
        controller.setPromptDelegate(new WebExtensionController.PromptDelegate() {
            @Override public GeckoResult<WebExtension.PermissionPromptResponse> onInstallPromptRequest(WebExtension ext, String[] perms, String[] origins, String[] data) {
                Log.i(TAG, "install prompt: " + ext.id + " -> allowed");
                return GeckoResult.fromValue(new WebExtension.PermissionPromptResponse(true, false, false));
            }
        });
        GeckoSession session = new GeckoSession();
        session.setContentDelegate(new GeckoSession.ContentDelegate() {
            @Override public void onExternalResponse(GeckoSession s, WebResponse response) {
                Log.i(TAG, "DOWNLOAD " + response.uri + " status=" + response.statusCode + " headers=" + response.headers);
            }
        });
        session.open(runtime);
        view.setSession(session);
        String url = getIntent().getStringExtra("url");
        controller.ensureBuiltIn("resource://android/assets/scan/", "scan@herbsdownloadmanager.org").accept(ext -> {
            Log.i(TAG, "scan extension ready: " + ext.id);
            ext.setMessageDelegate(new WebExtension.MessageDelegate() {
                @Override public void onConnect(WebExtension.Port port) {
                    port.setDelegate(new WebExtension.PortDelegate() {
                        @Override public void onPortMessage(Object message, WebExtension.Port p) { Log.i(TAG, String.valueOf(message)); }
                    });
                }
            }, "hdmscan");
            if (getIntent().getBooleanExtra("noubo", false)) {  // control run: no ad blocker
                Log.i(TAG, "control run without uBlock Origin");
                if (url != null) view.postDelayed(() -> session.loadUri(url), 3000);
                return;
            }
            controller.install("resource://android/assets/ubo.xpi").accept(ubo -> {
                Log.i(TAG, "uBlock Origin installed: " + ubo.id + " " + ubo.metaData.version);
                if (url != null) view.postDelayed(() -> session.loadUri(url), 8000);
            }, e -> Log.e(TAG, "uBlock Origin install failed", e));
        }, e -> Log.e(TAG, "scan extension failed", e));
    }
}
