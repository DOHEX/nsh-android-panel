package io.github.dohex.nsh.panel;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;

/**
 * JNI bridge between Rust panel host and Android Java PanelActivity / PanelSessionRegistry.
 */
public final class PanelBridge {

    private PanelBridge() {}

    /**
     * Native hook called when a panel session is created and context is initialized.
     */
    public static native void nativeOnPanelCreated(String panelId, String contextJson);

    /**
     * Native hook called when a panel session activity is destroyed.
     */
    public static native void nativeOnPanelDestroyed(String panelId);

    /**
     * Native hook called when new parameters are delivered to an active panel via onNewIntent.
     */
    public static native void nativeOnParamsChanged(String panelId, String paramsJson);

    /**
     * Native hook called when system cross-window blur availability changes.
     */
    public static native void nativeOnBlurChanged(boolean blurEnabled);

    /**
     * Opens or updates a transparent overlay panel session activity.
     *
     * @param context the presenting activity or application context
     * @param optionsJson the serialized options JSON string
     */
    public static void openPanel(Context context, String optionsJson) {
        Context targetContext = context;
        if (targetContext == null) {
            Object active = PanelSessionRegistry.getActiveSession();
            if (active instanceof Context) {
                targetContext = (Context) active;
            } else {
                Object presenting = PanelSessionRegistry.getPresentingActivity();
                if (presenting instanceof Context) {
                    targetContext = (Context) presenting;
                }
            }
        }

        if (targetContext == null) {
            return;
        }

        Intent intent = PanelActivity.createIntent(targetContext, optionsJson);
        if (!(targetContext instanceof Activity)) {
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        }
        targetContext.startActivity(intent);
    }

    /**
     * Closes and finishes the active panel session activity.
     *
     * @param context optional calling context
     */
    public static void closePanel(Context context) {
        Object active = PanelSessionRegistry.getActiveSession();
        if (active instanceof Activity) {
            ((Activity) active).finish();
            return;
        }
        if (context instanceof Activity) {
            ((Activity) context).finish();
        }
    }

    /**
     * Resolves the application's launch Intent via PackageManager.getLaunchIntentForPackage
     * and brings the primary Activity to the foreground.
     *
     * @param context optional calling context (resolves active panel or presenting activity if null)
     * @param closePanel whether to finish the active panel activity (default true)
     */
    public static void openMainApp(Context context, boolean closePanel) {
        Context targetContext = context;
        if (targetContext == null) {
            Object active = PanelSessionRegistry.getActiveSession();
            if (active instanceof Context) {
                targetContext = (Context) active;
            } else {
                Object presenting = PanelSessionRegistry.getPresentingActivity();
                if (presenting instanceof Context) {
                    targetContext = (Context) presenting;
                }
            }
        }

        if (targetContext != null) {
            android.content.pm.PackageManager pm = targetContext.getPackageManager();
            if (pm != null) {
                Intent launchIntent = pm.getLaunchIntentForPackage(targetContext.getPackageName());
                if (launchIntent != null) {
                    if (!(targetContext instanceof Activity)) {
                        launchIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                    }
                    targetContext.startActivity(launchIntent);
                }
            }
        }

        if (closePanel) {
            closePanel(targetContext);
        }
    }

    /**
     * Resolves the application's launch Intent and brings the primary Activity to the foreground.
     *
     * @param closePanel whether to finish the active panel activity (default true)
     */
    public static void openMainApp(boolean closePanel) {
        openMainApp(null, closePanel);
    }

    /**
     * Whether the transparent panel host is supported on this Android environment.
     */
    public static boolean isSupported() {
        return true;
    }
}
