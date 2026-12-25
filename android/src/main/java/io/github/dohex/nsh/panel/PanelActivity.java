package io.github.dohex.nsh.panel;

import android.animation.Animator;
import android.animation.AnimatorListenerAdapter;
import android.animation.ValueAnimator;
import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;

import com.longbridge.nsh.NshView;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.function.Consumer;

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

    // Cross-window blur animation and tracking
    private ValueAnimator blurAnimator = null;
    private int currentBlurRadiusPx = 0;
    private float desiredBlurRadiusDp = 0.0f;
    private boolean isBlurActive = false;
    private Consumer<Boolean> blurEnabledListener = null;

    // Back navigation handling
    private OnBackInvokedCallback onBackInvokedCallback = null;
    private boolean isClosing = false;

    /**
     * Fluent builder constructing a configured launch Intent for PanelActivity.
     */
    public static final class IntentBuilder extends Intent {
        private String source = null;
        private String paramsJson = null;
        private final Map<String, Object> optionsMap = new LinkedHashMap<>();

        public IntentBuilder(Context context) {
            super(context, PanelActivity.class);
        }

        public IntentBuilder source(String source) {
            this.source = source;
            if (source != null) {
                putExtra(EXTRA_SOURCE, source);
            } else {
                removeExtra(EXTRA_SOURCE);
            }
            return this;
        }

        public IntentBuilder params(String paramsJson) {
            this.paramsJson = paramsJson;
            if (paramsJson != null) {
                putExtra(EXTRA_PARAMS_JSON, paramsJson);
                try {
                    optionsMap.put("params", PanelOptionsHelper.parseJson(paramsJson));
                } catch (Exception ignored) {
                    optionsMap.put("params", paramsJson);
                }
            } else {
                removeExtra(EXTRA_PARAMS_JSON);
                optionsMap.remove("params");
            }
            updateOptionsExtra();
            return this;
        }

        public IntentBuilder blur(boolean blur) {
            optionsMap.put("blur", blur);
            updateOptionsExtra();
            return this;
        }

        public IntentBuilder blurRadiusDp(float blurRadiusDp) {
            optionsMap.put("blurRadiusDp", PanelOptionsHelper.clampBlurRadius(blurRadiusDp));
            updateOptionsExtra();
            return this;
        }

        public IntentBuilder blurInMs(int blurInMs) {
            optionsMap.put("blurInMs", PanelOptionsHelper.clampDuration(blurInMs));
            updateOptionsExtra();
            return this;
        }

        public IntentBuilder blurOutMs(int blurOutMs) {
            optionsMap.put("blurOutMs", PanelOptionsHelper.clampDuration(blurOutMs));
            updateOptionsExtra();
            return this;
        }

        public IntentBuilder dimAmount(float dimAmount) {
            optionsMap.put("dimAmount", PanelOptionsHelper.clampDimAmount(dimAmount));
            updateOptionsExtra();
            return this;
        }

        public IntentBuilder statusBarAppearance(String statusBarAppearance) {
            optionsMap.put("statusBarAppearance", PanelOptionsHelper.normalizeBarAppearance(statusBarAppearance));
            updateOptionsExtra();
            return this;
        }

        public IntentBuilder navigationBarAppearance(String navigationBarAppearance) {
            optionsMap.put("navigationBarAppearance", PanelOptionsHelper.normalizeBarAppearance(navigationBarAppearance));
            updateOptionsExtra();
            return this;
        }

        public IntentBuilder softInputMode(String softInputMode) {
            optionsMap.put("softInputMode", PanelOptionsHelper.normalizeSoftInputMode(softInputMode));
            updateOptionsExtra();
            return this;
        }

        public IntentBuilder showWhenLocked(boolean showWhenLocked) {
            optionsMap.put("showWhenLocked", showWhenLocked);
            updateOptionsExtra();
            return this;
        }

        public IntentBuilder closeOnStop(boolean closeOnStop) {
            optionsMap.put("closeOnStop", closeOnStop);
            updateOptionsExtra();
            return this;
        }

        public IntentBuilder systemTransition(boolean systemTransition) {
            optionsMap.put("systemTransition", systemTransition);
            updateOptionsExtra();
            return this;
        }

        public IntentBuilder devServerUrl(String devServerUrl) {
            if (devServerUrl != null) {
                optionsMap.put("devServerUrl", devServerUrl);
            } else {
                optionsMap.remove("devServerUrl");
            }
            updateOptionsExtra();
            return this;
        }

        private void updateOptionsExtra() {
            if (optionsMap.isEmpty()) {
                removeExtra(EXTRA_OPTIONS_JSON);
            } else {
                putExtra(EXTRA_OPTIONS_JSON, PanelOptionsHelper.toJson(optionsMap));
            }
        }

        public Intent build() {
            return this;
        }
    }

    /**
     * Intent factory creating a fluent builder for PanelActivity launch intent.
     */
    public static IntentBuilder intent(Context context) {
        return new IntentBuilder(context);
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

        suppressOpenTransition();
        registerBackCallback();
        registerBlurListener();

        boolean blurAvailable = isBlurAvailable();
        boolean blurEnabled = blurAvailable && options.blur;
        this.isBlurActive = blurEnabled;
        this.desiredBlurRadiusDp = blurEnabled ? options.blurRadiusDp : 0.0f;

        applyWindowOptions();

        if (blurEnabled && blurAvailable) {
            float density = getResources().getDisplayMetrics().density;
            int targetPx = PanelOptionsHelper.dpToPx(options.blurRadiusDp, density);
            animateBlur(targetPx, options.blurInMs, null);
        }

        PanelOptionsHelper.ExtractedPayload payload = extractIntentPayload(intent, this.options.params);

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
        PanelBridge.nativeOnBlurChanged(blurAvailable);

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

        // Edge-to-edge
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            getWindow().setDecorFitsSystemWindows(false);
        } else {
            int flags = getWindow().getDecorView().getSystemUiVisibility();
            flags |= View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                    | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION;
            getWindow().getDecorView().setSystemUiVisibility(flags);
        }

        // Status bar & navigation bar appearance (WindowInsetsController on API 30+, avoiding deprecated color setters)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            WindowInsetsController controller = getWindow().getInsetsController();
            if (controller != null) {
                if ("light".equals(options.statusBarAppearance)) {
                    controller.setSystemBarsAppearance(
                            WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS,
                            WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                    );
                } else if ("dark".equals(options.statusBarAppearance)) {
                    controller.setSystemBarsAppearance(
                            0,
                            WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                    );
                }

                if ("light".equals(options.navigationBarAppearance)) {
                    controller.setSystemBarsAppearance(
                            WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS,
                            WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
                    );
                } else if ("dark".equals(options.navigationBarAppearance)) {
                    controller.setSystemBarsAppearance(
                            0,
                            WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
                    );
                }
            }
        } else {
            int flags = getWindow().getDecorView().getSystemUiVisibility();
            if ("light".equals(options.statusBarAppearance)) {
                flags |= View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR;
            } else if ("dark".equals(options.statusBarAppearance)) {
                flags &= ~View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR;
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                if ("light".equals(options.navigationBarAppearance)) {
                    flags |= View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
                } else if ("dark".equals(options.navigationBarAppearance)) {
                    flags &= ~View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
                }
            }
            getWindow().getDecorView().setSystemUiVisibility(flags);
        }

        if (options.showWhenLocked) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O_MR1) {
                setShowWhenLocked(true);
            } else {
                getWindow().addFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED);
            }
        } else {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O_MR1) {
                setShowWhenLocked(false);
            } else {
                getWindow().clearFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED);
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

    public boolean isBlurAvailable() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            WindowManager wm = getSystemService(WindowManager.class);
            return wm != null && wm.isCrossWindowBlurEnabled();
        }
        return false;
    }

    private void registerBlurListener() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            WindowManager wm = getSystemService(WindowManager.class);
            if (wm != null) {
                blurEnabledListener = (enabled) -> {
                    onCrossWindowBlurEnabledChanged(Boolean.TRUE.equals(enabled));
                };
                wm.addCrossWindowBlurEnabledListener(getMainExecutor(), blurEnabledListener);
            }
        }
    }

    private void unregisterBlurListener() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            if (blurEnabledListener != null) {
                WindowManager wm = getSystemService(WindowManager.class);
                if (wm != null) {
                    wm.removeCrossWindowBlurEnabledListener(blurEnabledListener);
                }
                blurEnabledListener = null;
            }
        }
    }

    private void onCrossWindowBlurEnabledChanged(boolean enabled) {
        PanelBridge.nativeOnBlurChanged(enabled);

        if (!enabled) {
            // System policy disabled blur (e.g. Battery Saver on)
            if (blurAnimator != null) {
                blurAnimator.cancel();
                blurAnimator = null;
            }
            currentBlurRadiusPx = 0;
            applyBlurRadiusToWindow(0);
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                getWindow().clearFlags(WindowManager.LayoutParams.FLAG_BLUR_BEHIND);
            }
        } else {
            // System policy re-enabled blur (e.g. Battery Saver off)
            if (isBlurActive && desiredBlurRadiusDp > 0.0f) {
                float density = getResources().getDisplayMetrics().density;
                int targetPx = PanelOptionsHelper.dpToPx(desiredBlurRadiusDp, density);
                int duration = (options != null) ? options.blurInMs : 300;
                animateBlur(targetPx, duration, null);
            }
        }
    }

    /**
     * Smoothly animates window blur to the given radius in DP over durationMs.
     */
    public void setBlur(float radiusDp, Integer durationMs) {
        float clampedDp = PanelOptionsHelper.clampBlurRadius(radiusDp);
        this.desiredBlurRadiusDp = clampedDp;
        this.isBlurActive = clampedDp > 0.0f;
        int duration = (durationMs != null && durationMs >= 0)
                ? durationMs
                : (options != null ? options.blurInMs : 300);

        if (!isBlurAvailable()) {
            currentBlurRadiusPx = 0;
            return;
        }

        float density = getResources().getDisplayMetrics().density;
        int targetPx = PanelOptionsHelper.dpToPx(clampedDp, density);
        animateBlur(targetPx, duration, null);
    }

    /**
     * Smoothly clears window blur over durationMs.
     */
    public void unblur(Integer durationMs) {
        this.desiredBlurRadiusDp = 0.0f;
        this.isBlurActive = false;
        int duration = (durationMs != null && durationMs >= 0)
                ? durationMs
                : (options != null ? options.blurOutMs : 200);

        if (!isBlurAvailable()) {
            currentBlurRadiusPx = 0;
            return;
        }

        animateBlur(0, duration, null);
    }

    private void animateBlur(int targetPx, int durationMs, Runnable onEnd) {
        if (blurAnimator != null) {
            blurAnimator.cancel();
            blurAnimator = null;
        }

        if (!isBlurAvailable()) {
            currentBlurRadiusPx = targetPx;
            if (onEnd != null) onEnd.run();
            return;
        }

        if (durationMs <= 0 || currentBlurRadiusPx == targetPx) {
            currentBlurRadiusPx = targetPx;
            applyBlurRadiusToWindow(targetPx);
            if (targetPx <= 0 && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                getWindow().clearFlags(WindowManager.LayoutParams.FLAG_BLUR_BEHIND);
            }
            if (onEnd != null) onEnd.run();
            return;
        }

        if (targetPx > 0 && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_BLUR_BEHIND);
        }

        ValueAnimator animator = ValueAnimator.ofInt(currentBlurRadiusPx, targetPx);
        animator.setDuration(durationMs);
        animator.addUpdateListener(animation -> {
            int radius = (Integer) animation.getAnimatedValue();
            currentBlurRadiusPx = radius;
            applyBlurRadiusToWindow(radius);
        });
        animator.addListener(new AnimatorListenerAdapter() {
            private boolean cancelled = false;

            @Override
            public void onAnimationCancel(Animator animation) {
                cancelled = true;
            }

            @Override
            public void onAnimationEnd(Animator animation) {
                if (blurAnimator == animation) {
                    blurAnimator = null;
                }
                if (!cancelled) {
                    currentBlurRadiusPx = targetPx;
                    applyBlurRadiusToWindow(targetPx);
                    if (targetPx <= 0 && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                        getWindow().clearFlags(WindowManager.LayoutParams.FLAG_BLUR_BEHIND);
                    }
                    if (onEnd != null) {
                        onEnd.run();
                    }
                }
            }
        });
        blurAnimator = animator;
        animator.start();
    }

    private void applyBlurRadiusToWindow(int radiusPx) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            try {
                WindowManager.LayoutParams lp = getWindow().getAttributes();
                lp.setBlurBehindRadius(radiusPx);
                getWindow().setAttributes(lp);
            } catch (Exception ignored) {
            }
        }
    }

    private void registerBackCallback() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            onBackInvokedCallback = this::handleBack;
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    OnBackInvokedDispatcher.PRIORITY_DEFAULT,
                    onBackInvokedCallback
            );
        }
    }

    private void unregisterBackCallback() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            if (onBackInvokedCallback != null) {
                getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(onBackInvokedCallback);
                onBackInvokedCallback = null;
            }
        }
    }

    public void handleBack() {
        if (view != null && view.handleBack()) {
            return;
        }
        closeWithUnblur();
    }

    public void closeWithUnblur() {
        if (isFinishing() || isDestroyed() || isClosing) {
            return;
        }
        isClosing = true;
        if (isBlurAvailable() && currentBlurRadiusPx > 0 && options != null && options.blurOutMs > 0) {
            animateBlur(0, options.blurOutMs, this::finish);
        } else {
            finish();
        }
    }

    private void suppressOpenTransition() {
        if (options != null && options.systemTransition) {
            return;
        }
        if (Build.VERSION.SDK_INT >= 34) {
            overrideActivityTransition(OVERRIDE_TRANSITION_OPEN, 0, 0);
        } else {
            overridePendingTransition(0, 0);
        }
    }

    private void suppressCloseTransition() {
        if (options != null && options.systemTransition) {
            return;
        }
        if (Build.VERSION.SDK_INT >= 34) {
            overrideActivityTransition(OVERRIDE_TRANSITION_CLOSE, 0, 0);
        } else {
            overridePendingTransition(0, 0);
        }
    }

    @Override
    public void finish() {
        super.finish();
        suppressCloseTransition();
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
            handleBack();
        } else {
            super.onBackPressed();
        }
    }

    private PanelOptionsHelper.ExtractedPayload extractIntentPayload(final Intent intent, Object defaultParams) {
        if (intent == null) {
            return PanelOptionsHelper.extractPayload(null, (PanelOptionsHelper.ExtraAccessor) null, defaultParams);
        }
        String action = intent.getAction();
        PanelOptionsHelper.ExtraAccessor extraAccessor = new PanelOptionsHelper.ExtraAccessor() {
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
        return PanelOptionsHelper.extractPayload(action, extraAccessor, defaultParams);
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
            String optionsJson = intent.getStringExtra(EXTRA_OPTIONS_JSON);
            if (optionsJson != null) {
                this.options = PanelOptionsHelper.updateOptions(this.options, optionsJson);
            }

            applyWindowOptions();

            if (this.options != null && this.options.blur && isBlurAvailable()) {
                setBlur(this.options.blurRadiusDp, this.options.blurInMs);
            } else if (this.options != null) {
                unblur(this.options.blurOutMs);
            }

            Object defaultParams = (optionsJson != null && this.options != null) ? this.options.params : null;
            PanelOptionsHelper.ExtractedPayload payload = extractIntentPayload(intent, defaultParams);

            String directParamsJson = intent.getStringExtra(EXTRA_PARAMS_JSON);
            String paramsJson = PanelOptionsHelper.extractParamsJson(
                    optionsJson,
                    directParamsJson,
                    payload.action,
                    payload.text,
                    payload.subject
            );

            if (payload.params != null) {
                if (this.options != null) {
                    this.options.params = payload.params;
                }
            } else if (!"null".equals(paramsJson)) {
                try {
                    Object parsed = PanelOptionsHelper.parseJson(paramsJson);
                    if (this.options != null) {
                        this.options.params = parsed;
                    }
                } catch (Exception ignored) {
                }
            }

            boolean blurEnabled = isBlurAvailable() && (this.options != null && this.options.blur);

            Map<String, Object> contextMap = PanelOptionsHelper.buildContextMap(
                    panelId,
                    payload.source,
                    blurEnabled,
                    payload.action,
                    payload.text,
                    payload.subject,
                    (this.options != null) ? this.options.params : payload.params
            );
            String contextJson = PanelOptionsHelper.buildContextJson(
                    panelId,
                    payload.source,
                    blurEnabled,
                    payload.action,
                    payload.text,
                    payload.subject,
                    (this.options != null) ? this.options.params : payload.params
            );

            if (view != null) {
                view.setParams(contextMap);
            }

            PanelBridge.nativeOnPayloadChanged(
                    panelId,
                    payload.source,
                    payload.action,
                    payload.text,
                    payload.subject,
                    paramsJson
            );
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
    protected void onDestroy() {
        if (blurAnimator != null) {
            blurAnimator.cancel();
            blurAnimator = null;
        }
        unregisterBlurListener();
        unregisterBackCallback();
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

    public int getCurrentBlurRadiusPx() {
        return currentBlurRadiusPx;
    }

    public float getDesiredBlurRadiusDp() {
        return desiredBlurRadiusDp;
    }

    public boolean isBlurActive() {
        return isBlurActive;
    }
}
