package io.github.dohex.nsh.panel;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.os.Bundle;
import android.util.Log;

import com.longbridge.nsh.NshView;

import java.io.IOException;
import java.io.InputStream;
import java.util.Map;

/**
 * Unexported, translucent single-task {@link Activity} hosting an NSH {@link NshView} for a
 * transparent overlay Panel Session.
 */
public final class PanelActivity extends Activity {
    private static final String TAG = "nsh-android-panel";
    private static final String ASSET_DIR = "nsh";
    private static final String ASSET_BUNDLE_ENTRY = ASSET_DIR + "/bundle.nshc";
    private static final String RUST_APP_META_KEY = "com.longbridge.nsh.RUST";

    private static final PanelSessionRegistry<PanelActivity> REGISTRY = new PanelSessionRegistry<>();

    private String panelId;
    private NshView view;

    /** Created by Android from the merged manifest. */
    public PanelActivity() {}

    static PanelSessionRegistry<PanelActivity> registry() {
        return REGISTRY;
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        Intent intent = getIntent();
        String source = intent != null ? intent.getStringExtra(PanelOptionsCodec.EXTRA_SOURCE) : null;
        String paramsJson = intent != null ? intent.getStringExtra(PanelOptionsCodec.EXTRA_PARAMS_JSON) : null;
        String optionsJson = intent != null ? intent.getStringExtra(PanelOptionsCodec.EXTRA_OPTIONS_JSON) : null;
        PanelOptionsCodec.LaunchPayload launch = PanelOptionsCodec.decodeLaunch(source, paramsJson, optionsJson);

        panelId = REGISTRY.register(this);

        view = new NshView(this);
        view.setBackgroundColor(Color.TRANSPARENT);

        Map<String, Object> hostParams = PanelOptionsCodec.buildHostParams(panelId, launch, false);
        if (!view.setParams(hostParams)) {
            Log.w(TAG, "NshView.setParams returned false for " + panelId);
        }
        if (!view.send(PanelOptionsCodec.HOST_EVENT_PANEL_CONTEXT, hostParams)) {
            Log.w(TAG, "NshView.send returned false for " + panelId);
        }
        PanelBridge.notifySessionStarted(panelId, PanelOptionsCodec.stringifyJson(hostParams));

        setContentView(view);

        PanelOptionsCodec.LaunchMode mode = PanelOptionsCodec.resolveLaunchMode(isRustApp(), hasAssetBundle());
        switch (mode) {
            case RUST_APP:
                view.runRustApp(ASSET_DIR);
                break;
            case ASSET_BUNDLE:
                if (!view.loadAssetBundle(ASSET_DIR)) {
                    Log.w(TAG, "NshView.loadAssetBundle returned false for " + ASSET_DIR);
                }
                break;
            case DEV_SERVER:
                String url = PanelOptionsCodec.resolveDevServerUrl(launch.options.devServerUrl);
                if (!view.connectDevServer(url)) {
                    Log.w(TAG, "NshView.connectDevServer returned false for " + url);
                }
                break;
        }
    }

    @Override
    protected void onDestroy() {
        String id = panelId;
        panelId = null;
        if (id != null) {
            REGISTRY.unregister(id);
            PanelBridge.notifySessionDestroyed(id);
        }
        if (view != null) {
            view.destroy();
            view = null;
        }
        super.onDestroy();
    }

    void finishPanel() {
        runOnUiThread(() -> {
            if (!isFinishing() && !isDestroyed()) {
                finish();
            }
        });
    }

    private boolean isRustApp() {
        try {
            ApplicationInfo info = getPackageManager()
                    .getApplicationInfo(getPackageName(), PackageManager.GET_META_DATA);
            return info.metaData != null && info.metaData.getBoolean(RUST_APP_META_KEY, false);
        } catch (PackageManager.NameNotFoundException e) {
            return false;
        }
    }

    private boolean hasAssetBundle() {
        try (InputStream stream = getAssets().open(ASSET_BUNDLE_ENTRY)) {
            return stream != null;
        } catch (IOException e) {
            return false;
        }
    }
}
