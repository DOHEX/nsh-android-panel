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

    private String panelId;
    private NshView view;
    private PanelOptionsHelper.Options options;

    /**
     * Intent factory creating a launch intent for PanelActivity.
     */
    public static Intent createIntent(Context context, String optionsJson) {
        Intent intent = new Intent(context, PanelActivity.class);
        if (optionsJson != null) {
            intent.putExtra(PanelOptionsHelper.EXTRA_OPTIONS_JSON, optionsJson);
        }
        return intent;
    }

    /**
     * Factory alias matching the intent(...) contract.
     */
    public static Intent intent(Context context, String optionsJson) {
        return createIntent(context, optionsJson);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        Intent intent = getIntent();
        String explicitId = (intent != null) ? intent.getStringExtra(PanelOptionsHelper.EXTRA_PANEL_ID) : null;
        if (explicitId != null && !explicitId.isEmpty()) {
            this.panelId = explicitId;
            PanelSessionRegistry.register(explicitId, this);
        } else {
            this.panelId = PanelSessionRegistry.allocate(this);
        }

        String optionsJson = (intent != null) ? intent.getStringExtra(PanelOptionsHelper.EXTRA_OPTIONS_JSON) : null;
        this.options = PanelOptionsHelper.parseOptions(optionsJson);

        applyWindowOptions();

        String source = extractSource(intent);
        String action = (intent != null) ? intent.getAction() : null;
        String text = extractText(intent);
        String subject = (intent != null) ? intent.getStringExtra(Intent.EXTRA_SUBJECT) : null;

        boolean blurEnabled = isBlurAvailable() && options.blur;

        Map<String, Object> contextMap = PanelOptionsHelper.buildContextMap(
                panelId,
                source,
                blurEnabled,
                action,
                text,
                subject,
                options.params
        );
        String contextJson = PanelOptionsHelper.buildContextJson(
                panelId,
                source,
                blurEnabled,
                action,
                text,
                subject,
                options.params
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

    private String extractSource(Intent intent) {
        if (intent == null) return "app";
        if (intent.hasExtra(PanelOptionsHelper.EXTRA_SOURCE)) {
            return intent.getStringExtra(PanelOptionsHelper.EXTRA_SOURCE);
        }
        String action = intent.getAction();
        if (Intent.ACTION_SEND.equals(action)) return "share";
        if (Intent.ACTION_PROCESS_TEXT.equals(action)) return "processText";
        if (action != null && !action.equals(Intent.ACTION_MAIN)) return "external";
        return "app";
    }

    private String extractText(Intent intent) {
        if (intent == null) return null;
        if (intent.hasExtra(Intent.EXTRA_PROCESS_TEXT)) {
            CharSequence cs = intent.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT);
            return cs != null ? cs.toString() : null;
        }
        if (intent.hasExtra(Intent.EXTRA_TEXT)) {
            CharSequence cs = intent.getCharSequenceExtra(Intent.EXTRA_TEXT);
            return cs != null ? cs.toString() : null;
        }
        return null;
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
        if (intent != null) {
            String optionsJson = intent.getStringExtra(PanelOptionsHelper.EXTRA_OPTIONS_JSON);
            String directParamsJson = intent.getStringExtra(PanelOptionsHelper.EXTRA_PARAMS_JSON);
            String action = intent.getAction();
            String text = extractText(intent);
            String subject = intent.getStringExtra(Intent.EXTRA_SUBJECT);

            if (optionsJson != null) {
                this.options = PanelOptionsHelper.updateOptions(this.options, optionsJson);
            }

            String paramsJson = PanelOptionsHelper.extractParamsJson(
                    optionsJson,
                    directParamsJson,
                    action,
                    text,
                    subject
            );

            if (directParamsJson != null || (optionsJson == null && (text != null || subject != null))) {
                try {
                    this.options.params = PanelOptionsHelper.parseJson(paramsJson);
                } catch (Exception ignored) {
                }
            }

            applyWindowOptions();

            String source = extractSource(intent);
            boolean blurEnabled = isBlurAvailable() && this.options.blur;

            Map<String, Object> contextMap = PanelOptionsHelper.buildContextMap(
                    panelId,
                    source,
                    blurEnabled,
                    action,
                    text,
                    subject,
                    this.options.params
            );

            if (view != null) {
                view.setParams(contextMap);
            }

            PanelBridge.nativeOnParamsChanged(panelId, paramsJson);
        }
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
