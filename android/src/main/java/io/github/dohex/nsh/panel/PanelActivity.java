package io.github.dohex.nsh.panel;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.view.WindowManager;

import com.longbridge.nsh.NshView;

import java.util.Map;

/**
 * Transparent overlay Panel Host activity providing cross-window blur and single-instance
 * lifecycle management for Native Shell (NSH) Android apps.
 */
public class PanelActivity extends Activity {

    /** Public stable Intent extra key carrying the panel session ID. */
    public static final String EXTRA_PANEL_ID = PanelOptionsHelper.EXTRA_PANEL_ID;

    /** Public stable Intent extra key carrying options JSON. */
    public static final String EXTRA_OPTIONS_JSON = PanelOptionsHelper.EXTRA_OPTIONS_JSON;

    /** Public stable Intent extra key carrying caller parameters JSON. */
    public static final String EXTRA_PARAMS_JSON = PanelOptionsHelper.EXTRA_PARAMS_JSON;

    /** Public stable Intent extra key carrying dev server WebSocket URL override. */
    public static final String EXTRA_DEV_SERVER_URL = PanelOptionsHelper.EXTRA_DEV_SERVER_URL;

    /** Public stable Intent extra key carrying entry origin source identifier. */
    public static final String EXTRA_SOURCE = PanelOptionsHelper.EXTRA_SOURCE;

    private String panelId;
    private NshView view;
    private PanelOptionsHelper.Options options;

    /**
     * Intent factory creating a default launch intent for PanelActivity.
     */
    public static Intent intent(Context context) {
        return createIntent(context, null, null, null);
    }

    /**
     * Factory alias matching the intent(Context, optionsJson) contract.
     */
    public static Intent intent(Context context, String optionsJson) {
        return createIntent(context, null, null, optionsJson);
    }

    /**
     * Factory alias matching the intent(Context, paramsJson, optionsJson) contract.
     */
    public static Intent intent(Context context, String paramsJson, String optionsJson) {
        return createIntent(context, null, paramsJson, optionsJson);
    }

    /**
     * Factory alias matching the intent(Context, source, paramsJson, optionsJson) contract.
     */
    public static Intent intent(Context context, String source, String paramsJson, String optionsJson) {
        return createIntent(context, source, paramsJson, optionsJson);
    }

    /**
     * Intent factory creating a launch intent for PanelActivity with options JSON.
     */
    public static Intent createIntent(Context context, String optionsJson) {
        return createIntent(context, null, null, optionsJson);
    }

    /**
     * Intent factory creating a launch intent for PanelActivity with params JSON and options JSON.
     */
    public static Intent createIntent(Context context, String paramsJson, String optionsJson) {
        return createIntent(context, null, paramsJson, optionsJson);
    }

    /**
     * Intent factory creating a launch intent for PanelActivity with source, params JSON, and options JSON.
     */
    public static Intent createIntent(Context context, String source, String paramsJson, String optionsJson) {
        Intent intent = new Intent(context, PanelActivity.class);
        if (source != null) {
            intent.putExtra(EXTRA_SOURCE, source);
        }
        if (paramsJson != null) {
            intent.putExtra(EXTRA_PARAMS_JSON, paramsJson);
        }
        if (optionsJson != null) {
            intent.putExtra(EXTRA_OPTIONS_JSON, optionsJson);
        }
        return intent;
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        Intent intent = getIntent();
        String explicitId = (intent != null) ? intent.getStringExtra(EXTRA_PANEL_ID) : null;
        if (explicitId != null && !explicitId.isEmpty()) {
            this.panelId = explicitId;
            PanelSessionRegistry.register(explicitId, this);
        } else {
            this.panelId = PanelSessionRegistry.allocate(this);
        }

        String optionsJson = (intent != null) ? intent.getStringExtra(EXTRA_OPTIONS_JSON) : null;
        this.options = PanelOptionsHelper.parseOptions(optionsJson);

        applyWindowOptions();

        PanelOptionsHelper.ExtractedPayload payload = extractIntentPayload(intent, this.options.params);
        boolean blurEnabled = isBlurAvailable() && options.blur;

        Map<String, Object> contextMap = PanelOptionsHelper.buildContextMap(
                panelId,
                payload.source,
                blurEnabled,
                payload.action,
                payload.text,
                payload.subject,
                payload.params
        );
        String contextJson = PanelOptionsHelper.buildContextJson(
                panelId,
                payload.source,
                blurEnabled,
                payload.action,
                payload.text,
                payload.subject,
                payload.params
        );

        PanelBridge.nativeOnPanelCreated(panelId, contextJson);

        view = new NshView(this);
        view.setParams(contextMap);
        setContentView(view);

        startAppEngine();
    }

    private void applyWindowOptions() {
        if (options.dimAmount > 0.0f) {
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
            getWindow().setDimAmount(options.dimAmount);
        } else {
            getWindow().clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
        }

        if (options.showWhenLocked) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O_MR1) {
                setShowWhenLocked(true);
            } else {
                getWindow().addFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED);
            }
        }

        if ("adjustResize".equals(options.softInputMode)) {
            getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        } else if ("adjustPan".equals(options.softInputMode)) {
            getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_PAN);
        } else if ("adjustNothing".equals(options.softInputMode)) {
            getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_NOTHING);
        }
    }

    private boolean isBlurAvailable() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            WindowManager wm = getSystemService(WindowManager.class);
            return wm != null && wm.isCrossWindowBlurEnabled();
        }
        return false;
    }

    private PanelOptionsHelper.ExtractedPayload extractIntentPayload(final Intent intent, Object defaultParams) {
        if (intent == null) {
            return PanelOptionsHelper.extractPayload(null, (PanelOptionsHelper.ExtraProvider) null, defaultParams);
        }
        String action = intent.getAction();
        PanelOptionsHelper.ExtraProvider extraProvider = new PanelOptionsHelper.ExtraProvider() {
            @Override
            public Object getExtra(String key) {
                try {
                    return intent.getCharSequenceExtra(key);
                } catch (Exception ignored) {
                    try {
                        return intent.getStringExtra(key);
                    } catch (Exception e) {
                        return null;
                    }
                }
            }

            @Override
            public boolean hasExtra(String key) {
                try {
                    return intent.hasExtra(key);
                } catch (Exception ignored) {
                    return false;
                }
            }
        };
        return PanelOptionsHelper.extractPayload(action, extraProvider, defaultParams);
    }

    private void startAppEngine() {
        if (isRustApp()) {
            view.runRustApp("nsh");
        } else if (hasAssetBundle()) {
            view.loadAssetBundle("nsh");
        } else {
            String devUrl = (options.devServerUrl != null && !options.devServerUrl.isEmpty())
                    ? options.devServerUrl
                    : "ws://127.0.0.1:8790/ws";
            view.connectDevServer(devUrl);
        }
    }

    private boolean isRustApp() {
        try {
            ApplicationInfo info = getPackageManager()
                    .getApplicationInfo(getPackageName(), PackageManager.GET_META_DATA);
            return info.metaData != null && info.metaData.getBoolean("com.longbridge.nsh.RUST", false);
        } catch (Exception ignored) {
            return false;
        }
    }

    private boolean hasAssetBundle() {
        try {
            String[] list = getAssets().list("nsh");
            if (list != null) {
                for (String name : list) {
                    if ("bundle.nshc".equals(name)) {
                        return true;
                    }
                }
            }
        } catch (Exception ignored) {
        }
        return false;
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);

        String optionsJson = (intent != null) ? intent.getStringExtra(EXTRA_OPTIONS_JSON) : null;
        this.options = PanelOptionsHelper.parseOptions(optionsJson);
        if (optionsJson != null) {
            applyWindowOptions();
        }

        PanelOptionsHelper.ExtractedPayload payload = extractIntentPayload(intent, this.options.params);
        boolean blurEnabled = isBlurAvailable() && options.blur;

        Map<String, Object> contextMap = PanelOptionsHelper.buildContextMap(
                panelId,
                payload.source,
                blurEnabled,
                payload.action,
                payload.text,
                payload.subject,
                payload.params
        );
        String contextJson = PanelOptionsHelper.buildContextJson(
                panelId,
                payload.source,
                blurEnabled,
                payload.action,
                payload.text,
                payload.subject,
                payload.params
        );

        if (view != null) {
            view.setParams(contextMap);
        }

        String paramsJson = PanelOptionsHelper.toJson(payload.params);
        PanelBridge.nativeOnParamsChanged(panelId, paramsJson);
    }

    @Override
    protected void onStop() {
        super.onStop();
        if (options != null && options.closeOnStop && !isFinishing()) {
            finish();
        }
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (view != null && view.handleBack()) {
            return;
        }
        super.onBackPressed();
    }

    @Override
    protected void onDestroy() {
        if (view != null) {
            view.destroy();
            view = null;
        }
        if (panelId != null) {
            PanelSessionRegistry.unregister(panelId);
            PanelBridge.nativeOnPanelDestroyed(panelId);
        }
        super.onDestroy();
    }

    public String getPanelId() {
        return panelId;
    }

    public NshView getNshView() {
        return view;
    }
}
