package io.github.dohex.nsh.panel;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.view.WindowManager;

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
     * Native hook called when an active panel receives an external intent payload or params update on re-launch.
     */
    public static native void nativeOnPayloadChanged(
            String panelId,
            String source,
            String action,
            String text,
            String subject,
            String paramsJson);

    /**
     * Native hook called when system cross-window blur availability changes.
     */
    public static native void nativeOnBlurChanged(boolean blurEnabled);

    /**
     * Opens or updates a transparent overlay panel session activity without an explicit Context.
     *
     * @param optionsJson the serialized options JSON string
     */
    public static void openPanel(String optionsJson) {
        openPanel(null, optionsJson);
    }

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
     * Closes and finishes the active panel session activity, unblurring first if active.
     */
    public static void closePanel() {
        closePanel(null);
    }

    /**
     * Closes and finishes the active panel session activity, unblurring first if active.
     *
     * @param context optional calling context
     */
    public static void closePanel(Context context) {
        Object active = PanelSessionRegistry.getActiveSession();
        if (active instanceof PanelActivity) {
            ((PanelActivity) active).runOnUiThread(() -> {
                ((PanelActivity) active).closeWithUnblur();
            });
            return;
        }
        if (context instanceof PanelActivity) {
            ((PanelActivity) context).runOnUiThread(() -> {
                ((PanelActivity) context).closeWithUnblur();
            });
            return;
        }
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
     * Smoothly animates blur on the active panel host window.
     *
     * @param radiusDp target blur radius in DP
     * @param durationMs animation duration in milliseconds (negative indicates default duration)
     */
    public static void setBlur(float radiusDp, int durationMs) {
        setBlur(radiusDp, durationMs >= 0 ? Integer.valueOf(durationMs) : null);
    }

    /**
     * Smoothly animates blur on the active panel host window.
     *
     * @param radiusDp target blur radius in DP
     * @param durationMs optional animation duration in milliseconds
     */
    public static void setBlur(float radiusDp, Integer durationMs) {
        Object active = PanelSessionRegistry.getActiveSession();
        if (active instanceof PanelActivity) {
            ((PanelActivity) active).runOnUiThread(() -> {
                ((PanelActivity) active).setBlur(radiusDp, durationMs);
            });
        }
    }

    /**
     * Smoothly clears blur on the active panel host window.
     *
     * @param durationMs animation duration in milliseconds (negative indicates default duration)
     */
    public static void unblur(int durationMs) {
        unblur(durationMs >= 0 ? Integer.valueOf(durationMs) : null);
    }

    /**
     * Smoothly clears blur on the active panel host window over durationMs.
     *
     * @param durationMs optional animation duration in milliseconds
     */
    public static void unblur(Integer durationMs) {
        Object active = PanelSessionRegistry.getActiveSession();
        if (active instanceof PanelActivity) {
            ((PanelActivity) active).runOnUiThread(() -> {
                ((PanelActivity) active).unblur(durationMs);
            });
        }
    }

    /**
     * Whether cross-window blur is supported on this Android environment.
     */
    public static boolean isBlurSupported() {
        return isBlurSupported(null);
    }

    /**
     * Whether cross-window blur is supported on this Android environment with the given context.
     *
     * @param context optional Context
     */
    public static boolean isBlurSupported(Context context) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            Context ctx = context;
            if (ctx == null) {
                Object active = PanelSessionRegistry.getActiveSession();
                if (active instanceof Context) {
                    ctx = (Context) active;
                } else {
                    Object presenting = PanelSessionRegistry.getPresentingActivity();
                    if (presenting instanceof Context) {
                        ctx = (Context) presenting;
                    }
                }
            }
            if (ctx != null) {
                WindowManager wm = ctx.getSystemService(WindowManager.class);
                return wm != null && wm.isCrossWindowBlurEnabled();
            }
        }
        return false;
    }

    /**
     * Whether the transparent panel host is supported on this Android environment.
     */
    public static boolean isSupported() {
        return true;
    }
}
