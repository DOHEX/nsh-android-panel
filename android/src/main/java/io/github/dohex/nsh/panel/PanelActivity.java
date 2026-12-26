package io.github.dohex.nsh.panel;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.os.Build;
import android.os.Bundle;
import android.util.Log;
import android.view.Window;
import android.view.WindowManager;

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
    private PanelOptionsCodec.Options currentOptions = PanelOptionsCodec.Options.defaults();
    private boolean blurEnabled = false;

    /** Created by Android from the merged manifest. */
    public PanelActivity() {}

    static PanelSessionRegistry<PanelActivity> registry() {
        return REGISTRY;
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        PanelOptionsCodec.LaunchPayload launch = decodeIntent(getIntent());

        panelId = REGISTRY.register(this);
        applyRuntimeOptions(launch.options);

        view = new NshView(this);
        view.setBackgroundColor(Color.TRANSPARENT);

        Map<String, Object> hostParams = PanelOptionsCodec.buildHostParams(panelId, launch, blurEnabled);
        deliverContext(hostParams);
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
                String url = PanelOptionsCodec.resolveDevServerUrl(currentOptions.devServerUrl);
                if (!view.connectDevServer(url)) {
                    Log.w(TAG, "NshView.connectDevServer returned false for " + url);
                }
                break;
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        if (intent == null) {
            return;
        }
        setIntent(intent);

        PanelOptionsCodec.LaunchPayload launch = decodeIntent(intent);
        if (panelId == null) {
            panelId = REGISTRY.register(this);
        }
        applyRuntimeOptions(launch.options);

        Map<String, Object> hostParams = PanelOptionsCodec.buildHostParams(panelId, launch, blurEnabled);
        deliverContext(hostParams);
        PanelBridge.notifyParamsChanged(panelId, PanelOptionsCodec.stringifyJson(hostParams));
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

    private void deliverContext(Map<String, Object> hostParams) {
        if (view == null) {
            return;
        }
        if (!view.setParams(hostParams)) {
            Log.w(TAG, "NshView.setParams returned false for " + panelId);
        }
        if (!view.send(PanelOptionsCodec.HOST_EVENT_PANEL_CONTEXT, hostParams)) {
            Log.w(TAG, "NshView.send returned false for " + panelId);
        }
    }

    private void applyRuntimeOptions(PanelOptionsCodec.Options options) {
        currentOptions = options != null ? options : PanelOptionsCodec.Options.defaults();
        Window window = getWindow();
        if (window != null) {
            if (currentOptions.dimAmount > 0.0f) {
                window.addFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
                window.setDimAmount(currentOptions.dimAmount);
            } else {
                window.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
                window.setDimAmount(0.0f);
            }
            window.setSoftInputMode(
                    (window.getAttributes().softInputMode & ~WindowManager.LayoutParams.SOFT_INPUT_MASK_ADJUST)
                            | resolveSoftInputModeFlag(currentOptions.softInputMode));
        }
        applyShowWhenLocked(currentOptions.showWhenLocked);
    }

    @SuppressWarnings("deprecation")
    private static int resolveSoftInputModeFlag(String mode) {
        if (PanelOptionsCodec.SOFT_INPUT_ADJUST_PAN.equals(mode)) {
            return WindowManager.LayoutParams.SOFT_INPUT_ADJUST_PAN;
        }
        if (PanelOptionsCodec.SOFT_INPUT_ADJUST_NOTHING.equals(mode)) {
            return WindowManager.LayoutParams.SOFT_INPUT_ADJUST_NOTHING;
        }
        return WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE;
    }

    private void applyShowWhenLocked(boolean show) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O_MR1) {
            setShowWhenLocked(show);
        } else {
            applyLegacyShowWhenLocked(show);
        }
    }

    @SuppressWarnings("deprecation")
    private void applyLegacyShowWhenLocked(boolean show) {
        Window window = getWindow();
        if (window == null) {
            return;
        }
        if (show) {
            window.addFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED);
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED);
        }
    }

    private static PanelOptionsCodec.LaunchPayload decodeIntent(Intent intent) {
        if (intent == null) {
            return PanelOptionsCodec.decodeLaunch(null, null, null, null, null, null, null);
        }
        String source = safeStringExtra(intent, PanelOptionsCodec.EXTRA_SOURCE);
        String paramsJson = safeStringExtra(intent, PanelOptionsCodec.EXTRA_PARAMS_JSON);
        String optionsJson = safeStringExtra(intent, PanelOptionsCodec.EXTRA_OPTIONS_JSON);
        String action = intent.getAction();
        String processText = safeCharSequenceExtra(intent, Intent.EXTRA_PROCESS_TEXT);
        String text = safeCharSequenceExtra(intent, Intent.EXTRA_TEXT);
        String subject = safeCharSequenceExtra(intent, Intent.EXTRA_SUBJECT);
        return PanelOptionsCodec.decodeLaunch(
                source, paramsJson, optionsJson, action, processText, text, subject);
    }

    private static String safeStringExtra(Intent intent, String key) {
        try {
            return intent.getStringExtra(key);
        } catch (RuntimeException e) {
            Log.w(TAG, "Ignoring unreadable string extra " + key + ": " + e.getMessage());
            return null;
        }
    }

    private static String safeCharSequenceExtra(Intent intent, String key) {
        try {
            CharSequence value = intent.getCharSequenceExtra(key);
            return value != null ? value.toString() : null;
        } catch (RuntimeException e) {
            Log.w(TAG, "Ignoring unreadable text extra " + key + ": " + e.getMessage());
            return null;
        }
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
