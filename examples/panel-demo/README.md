# Panel Demo App

End-to-end example Native Shell (NSH) Android application demonstrating `nsh-android-panel`.

## Features Demonstrated

1. **Synchronous First-Frame Context Routing**:
   - `Panel.parseContext(host.params)` reads `nshPanel` from startup params on the very first frame.
   - If present, routes immediately to the transparent overlay panel UI without flashing the main app.
   - If absent, renders the standard primary application window.
2. **Overlay Panel UI & Lifecycle**:
   - Semi-transparent backdrop and bottom-sheet panel layout.
   - Smooth dismiss sequence: `Panel.unblur(200)` followed by `Panel.close()`.
   - Real-time parameter updates: `Panel.onParamsChange` hears singleTask `onNewIntent` re-launch payloads.
   - Live cross-window blur state: `Panel.onBlurChange` hears system blur toggles.
3. **Main App Handoff Channel**:
   - Panel triggers `Panel.openMainApp({ params: { ... }, closePanel: true })`.
   - Main application hears payloads through `Panel.onMainAppHandoff` (buffered if main app is cold-started, delivered immediately if warm).
4. **Zero Java & Zero Gradle Setup**:
   - Directly declared in `nsh.json` under `"dependencies"` and `"android.application"`.
   - `<activity-alias>` declarations for `ACTION_PROCESS_TEXT` (text selection menu) and `ACTION_SEND` (share sheet).

## Verification

Run the automated APK packaging and manifest inspection script:

```sh
./verify-apk.sh
```
