package com.longbridge.nsh;

import android.content.Context;
import android.widget.FrameLayout;

/**
 * Compile-time stub for NshView, providing signatures matching NSH runtime view methods.
 * This stub is used solely during AAR compilation and is not packaged into classes.jar.
 */
public class NshView extends FrameLayout {

    public NshView(Context context) {
        super(context);
    }

    public boolean setParams(Object params) {
        return true;
    }

    public boolean send(String name, Object data) {
        return true;
    }

    public boolean loadAssetBundle(String dir) {
        return true;
    }

    public void runRustApp(String dir) {}

    public boolean connectDevServer(String url) {
        return true;
    }

    public boolean handleBack() {
        return false;
    }

    public void destroy() {}
}
