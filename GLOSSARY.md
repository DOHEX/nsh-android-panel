# nsh-android-panel

A Rust crate and nshm providing a transparent overlay panel Activity with cross-window blur for Native Shell (NSH) Android apps.

## Language

**Panel Host**:
The underlying translucent Android Activity (`PanelActivity`) and theme infrastructure hosting a transparent overlay window.
_Avoid_: Floating window, overlay service, system window

**Panel Session**:
The active lifecycle and window state of an open **Panel Host**, managed as a single-task activity instance with a unique session ID.
_Avoid_: Modal window, popup activity, dialog

**Panel Context**:
The structured startup metadata and caller parameters decoded synchronously on the first frame under the reserved `nshPanel` namespace.
_Avoid_: Launch intent, startup bundle, raw params

**Main App Handoff**:
The in-process channel that brings the primary application Activity to the foreground and delivers parameters from a **Panel Session**.
_Avoid_: Activity transfer, IPC, intent relay

**Cross-Window Blur**:
Hardware-accelerated background blur rendered behind the **Panel Host** window using Android 12+ `FLAG_BLUR_BEHIND` and `setBlurBehindRadius`.
_Avoid_: In-window blur, background blur filter, scrim blur

**Seam**:
The public boundary separating the platform-independent `Panel` module from the Android JNI or fake host **Adapter**.
_Avoid_: Internal mock, private bridge

**Adapter**:
The environment-specific implementation of the platform **Seam** (such as `AndroidPanelHost` for Android runtime or `FakePanelHost` for headless tests).
_Avoid_: Driver, provider
