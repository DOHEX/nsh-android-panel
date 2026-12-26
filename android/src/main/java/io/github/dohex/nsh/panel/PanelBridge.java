package io.github.dohex.nsh.panel;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.util.Log;

/**
 * JNI bridge invoked by Rust ({@code src/android.rs}) to open, inspect, and close
 * {@link PanelActivity} sessions without requiring {@code capabilities.host} entries.
 */
public final class PanelBridge {
    private static final String TAG = "nsh-android-panel";

    private PanelBridge() {}

    /**
     * Launches {@link PanelActivity} from {@code context}, returning {@code null} on success or an
     * error message on failure.
     */
    public static String open(Context context, String source, String paramsJson, String optionsJson) {
        if (context == null) {
            return "no Android Context available to launch PanelActivity";
        }
        try {
            Intent intent = new Intent(context, PanelActivity.class);
            if (source != null) {
                intent.putExtra(PanelOptionsCodec.EXTRA_SOURCE, source);
            }
            if (paramsJson != null) {
                intent.putExtra(PanelOptionsCodec.EXTRA_PARAMS_JSON, paramsJson);
            }
            if (optionsJson != null) {
                intent.putExtra(PanelOptionsCodec.EXTRA_OPTIONS_JSON, optionsJson);
            }
            if (!(context instanceof Activity)) {
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            }
            context.startActivity(intent);
            return null;
        } catch (Throwable t) {
            String message = t.getMessage();
            return message != null && !message.isEmpty() ? message : t.getClass().getSimpleName();
        }
    }

    /**
     * Closes the calling {@link PanelActivity} when {@code presentingActivity} is one, otherwise
     * closes the active session in the registry.
     */
    public static boolean close(Activity presentingActivity) {
        PanelActivity target;
        if (presentingActivity instanceof PanelActivity) {
            target = (PanelActivity) presentingActivity;
        } else {
            target = PanelActivity.registry().active();
        }
        if (target == null) {
            return false;
        }
        target.finishPanel();
        return true;
    }

    /**
     * Launches the app's primary Activity via {@link PackageManager#getLaunchIntentForPackage} and
     * optionally closes the active {@link PanelActivity}, returning {@code null} on success or an
     * error message on failure.
     */
    public static String openMainApp(Context context, boolean closePanel) {
        if (context == null) {
            return "no Android Context available to launch main Activity";
        }
        try {
            PackageManager pm = context.getPackageManager();
            String packageName = context.getPackageName();
            Intent launchIntent = pm != null ? pm.getLaunchIntentForPackage(packageName) : null;
            if (launchIntent == null) {
                return "no launch Intent found for package " + packageName;
            }
            launchIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED);
            context.startActivity(launchIntent);
            if (closePanel) {
                PanelActivity target = context instanceof PanelActivity
                        ? (PanelActivity) context
                        : PanelActivity.registry().active();
                if (target != null) {
                    target.finishPanel();
                }
            }
            return null;
        } catch (Throwable t) {
            String message = t.getMessage();
            return message != null && !message.isEmpty() ? message : t.getClass().getSimpleName();
        }
    }

    /** Returns the active {@code panelId}, or {@code null} when no session is live. */
    public static String activePanelId() {
        return PanelActivity.registry().activePanelId();
    }

    static void notifySessionStarted(String panelId, String contextJson) {
        try {
            nativeOnSessionStarted(panelId, contextJson);
        } catch (UnsatisfiedLinkError e) {
            Log.w(TAG, "nativeOnSessionStarted unavailable: " + e.getMessage());
        }
    }

    static void notifyParamsChanged(String panelId, String contextJson) {
        try {
            nativeOnParamsChanged(panelId, contextJson);
        } catch (UnsatisfiedLinkError e) {
            Log.w(TAG, "nativeOnParamsChanged unavailable: " + e.getMessage());
        }
    }

    static void notifySessionDestroyed(String panelId) {
        try {
            nativeOnSessionDestroyed(panelId);
        } catch (UnsatisfiedLinkError e) {
            Log.w(TAG, "nativeOnSessionDestroyed unavailable: " + e.getMessage());
        }
    }

    static native void nativeOnSessionStarted(String panelId, String contextJson);

    static native void nativeOnParamsChanged(String panelId, String contextJson);

    static native void nativeOnSessionDestroyed(String panelId);
}
