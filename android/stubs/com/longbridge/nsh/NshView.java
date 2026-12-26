package com.longbridge.nsh;

import android.content.Context;
import android.widget.FrameLayout;

/**
 * Compile-only stub mirroring the public API surface of {@code com.longbridge.nsh.NshView} in
 * NSH 0.11.0. Never packaged into {@code classes.jar}.
 */
public class NshView extends FrameLayout {
    public NshView(Context context) {
        super(context);
    }

    public boolean setParams(Object params) {
        throw new UnsupportedOperationException("compile-only stub");
    }

    public boolean send(String name, Object data) {
        throw new UnsupportedOperationException("compile-only stub");
    }

    public void runRustApp(String dir) {
        throw new UnsupportedOperationException("compile-only stub");
    }

    public boolean loadAssetBundle(String dir) {
        throw new UnsupportedOperationException("compile-only stub");
    }

    public boolean connectDevServer(String url) {
        throw new UnsupportedOperationException("compile-only stub");
    }

    public boolean handleBack() {
        throw new UnsupportedOperationException("compile-only stub");
    }

    public void destroy() {
        throw new UnsupportedOperationException("compile-only stub");
    }
}
