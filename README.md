# nsh-android-panel

Transparent overlay panel Activity with cross-window blur for [Native Shell (NSH)](https://nsh.dev) Android apps, packaged as an [nshm](https://nsh.dev/docs/nshm).

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Android Min SDK](https://img.shields.io/badge/minSdk-26-green.svg)](https://developer.android.com/about/dashboards)
[![Cross-Window Blur](https://img.shields.io/badge/blur-API%2031%2B-blueviolet.svg)](https://developer.android.com/guide/topics/ui/look-and-feel/window-blur)

## Overview & Architecture

`nsh-android-panel` provides an out-of-the-process-dialog, full-fidelity transparent overlay Activity for Android NSH apps with zero Java code and zero Gradle configuration. It allows downstream apps to present bottom sheets, quick command palettes, contextual detail overlays, and floating tools with native hardware-accelerated cross-window blur behind the panel window.

### Architecture Decisions (ADRs)

- **[ADR-0001: Translucent Activity Host & Deterministic AAR](docs/adr/0001-transparent-overlay-activity-host.md)**: Uses a dedicated translucent Activity (`io.github.dohex.nsh.panel.PanelActivity`) with `@style/NshAndroidPanel.Theme`, `taskAffinity="${applicationId}.panel"`, and `launchMode="singleTask"`, packaged into a byte-reproducible AAR linked deterministically via `aapt2`.
- **[ADR-0002: Direct JNI Native Module Seam](docs/adr/0002-direct-jni-module-seam.md)**: Exposes controls through `#[native_module("nsh-android-panel")]` directly over JNI with a static Java session registry, eliminating `host.post`/`host.call` plumbing and avoiding any need for `capabilities.host` in downstream apps.
- **[ADR-0003: Single-Entry Dispatch & Namespaced Context](docs/adr/0003-single-entry-dispatch-and-namespaced-context.md)**: Runs the app's standard entry (`App.tsx` or `src/lib.rs`) across both main and panel windows, passing structured session metadata under the reserved `nshPanel` namespace.
- **[ADR-0004: Exclusion of System Entry Features](docs/adr/0004-exclusion-of-system-entry-features.md)**: Rather than opinionated Cargo features, exposes a stable `PanelActivity` class name, Java `PanelActivity.intent(...)` factory, and automatic intent text extraction for downstream `<activity-alias>` entries.
- See the [GLOSSARY.md](GLOSSARY.md) for domain terminology (**Panel Host**, **Panel Session**, **Panel Context**, **Main App Handoff**, **Cross-Window Blur**).

---

## Installation

Add `nsh-android-panel` to an existing NSH app with zero Java or Gradle setup:

```sh
nsh add github:DOHEX/nsh-android-panel
```

Or reference a local development checkout in `nsh.json`:

```json
{
  "name": "My App",
  "id": "com.example.myapp",
  "dependencies": {
    "nsh-android-panel": {
      "path": "../nsh-android-panel"
    }
  }
}
```

---

## TSX Usage Recipes

### 1. Synchronous First-Frame Context Routing

Read `host.params` synchronously on the first frame via `Panel.parseContext`. This guarantees that an overlay panel Activity immediately renders its panel UI on frame 1 without any visual flash or rendering the main app:

```tsx
import { host, mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { Panel, type PanelContext } from "nsh-android-panel";

export function App() {
  const panelContext = Panel.parseContext(host.params);
  if (panelContext) {
    return <OverlayPanel context={panelContext} />;
  }
  return <MainApp />;
}

mount(() => <Window id="main">{App}</Window>);
```

### 2. Opening a Panel Session

Open a panel from the main app with custom blur, animation, and soft input options:

```tsx
import { Panel } from "nsh-android-panel";

function openQuickNote() {
  Panel.open({
    params: { folder: "inbox", draftId: 42 },
    blur: true,
    blurRadiusDp: 32,
    blurInMs: 300,
    blurOutMs: 200,
    dimAmount: 0.15,
    statusBarAppearance: "auto",
    softInputMode: "adjustResize",
  });
}
```

### 3. Synchronized Dismissal Animation

Coordinate UI sheet dismiss animations with native cross-window blur clearing and Activity termination:

```tsx
import { Panel } from "nsh-android-panel";

function dismissPanel() {
  // Smoothly fade out blur over 200ms
  Panel.unblur(200);
  // Finish the panel Activity
  Panel.close();
}
```

### 4. Handling Live Parameter Updates (`onParamsChange`)

When a panel is already open and launched again (via `singleTask` or an `<activity-alias>`), the running panel receives live parameter updates without restarting the Activity:

```tsx
function OverlayPanel(props: { context: PanelContext }) {
  const currentParams = signal(props.context.params);

  // Subscribes to live singleTask onNewIntent parameter updates
  Panel.onParamsChange((newParams) => {
    currentParams.set(newParams);
  });

  return (
    <View style={{ flex: 1 }}>
      <Text>Active Params: {JSON.stringify(currentParams())}</Text>
    </View>
  );
}
```

### 5. Listening to Blur Availability Changes (`onBlurChange`)

On Android 12+ (API 31+), cross-window blur can be dynamically enabled or disabled by the user or by system Battery Saver mode:

```tsx
function OverlayPanel(props: { context: PanelContext }) {
  const blurActive = signal(props.context.blurEnabled);

  // Re-evaluates when system blur availability toggles
  Panel.onBlurChange((isAvailable) => {
    blurActive.set(isAvailable);
  });

  return (
    <View style={{ backgroundColor: blurActive() ? "rgba(0,0,0,0.2)" : "#1e293b" }}>
      <Text>Blur Status: {blurActive() ? "Blurred" : "Opaque"}</Text>
    </View>
  );
}
```

### 6. Main App Handoff Channel

A panel session can bring the main application to the foreground and pass structured data back, automatically buffered if the main app needs a cold start:

```tsx
// Inside Panel Overlay:
function sendToMainApp() {
  Panel.openMainApp({
    params: { noteText: "Saved from overlay", action: "save_and_view" },
    closePanel: true,
  });
}

// Inside Main Application:
function MainApp() {
  const handoffs = signal<any[]>([]);

  // Listens for handoffs delivered from panel sessions
  Panel.onMainAppHandoff((data) => {
    handoffs.update((list) => [...list, data]);
  });

  return (
    <View style={{ flex: 1 }}>
      <Text>Received {handoffs().length} handoffs</Text>
    </View>
  );
}
```

---

## Pure Rust Usage

In pure Rust NSH applications (`nsh.json` with `"rust": "."`), interact directly with `Panel`:

```rust
use nsh_android_panel::{Panel, PanelOptions, OpenMainAppOptions};
use nsh_core::JsonValue;

// Synchronously read current panel context on startup:
if let Some(context) = Panel::current() {
    println!("Running in panel session: {}, source: {:?}", context.id, context.source);
} else {
    println!("Running as primary main application");
}

// Open a panel programmatically:
let opts = PanelOptions {
    params: Some(JsonValue::from_iter([("key", JsonValue::from("value"))])),
    blur: Some(true),
    blur_radius_dp: Some(32.0),
    ..Default::default()
};
Panel::open(Some(opts)).expect("panel launched");

// Adjust or clear blur:
Panel::set_blur(48.0, Some(250));
Panel::unblur(Some(200));

// Close session:
Panel::close();

// Bring main app to foreground with handoff:
Panel::open_main_app(Some(OpenMainAppOptions {
    params: Some(JsonValue::from("handoff-data")),
    close_panel: Some(true),
}));
```

---

## `<activity-alias>` Recipes in `nsh.json`

Add entry points into `PanelActivity` directly in `nsh.json` under `android.application`. NSH merges these into the final `AndroidManifest.xml` during `nsh package --target android`:

### 1. Text Selection Action (`ACTION_PROCESS_TEXT`)

Enables opening the panel when the user selects text in any app (e.g. for quick translation or dictionary lookup):

```json
{
  "android": {
    "application": [
      "<activity-alias android:name=\"${applicationId}.TextSelectionPanel\" android:targetActivity=\"io.github.dohex.nsh.panel.PanelActivity\" android:exported=\"true\"><intent-filter><action android:name=\"android.intent.action.PROCESS_TEXT\" /><category android:name=\"android.intent.category.DEFAULT\" /><data android:mimeType=\"text/plain\" /></intent-filter></activity-alias>"
    ]
  }
}
```

Selected text is automatically extracted and populated in `PanelContext.text` and `PanelContext.action`.

### 2. Share Sheet Target (`ACTION_SEND`)

Enables sharing plain text or URLs directly into an overlay panel:

```json
{
  "android": {
    "application": [
      "<activity-alias android:name=\"${applicationId}.SharePanel\" android:targetActivity=\"io.github.dohex.nsh.panel.PanelActivity\" android:exported=\"true\"><intent-filter><action android:name=\"android.intent.action.SEND\" /><category android:name=\"android.intent.category.DEFAULT\" /><data android:mimeType=\"text/plain\" /></intent-filter></activity-alias>"
    ]
  }
}
```

Shared text is automatically populated in `PanelContext.text` (and subject in `PanelContext.subject`).

### 3. Quick Settings Tile or Custom Launcher

```json
{
  "android": {
    "application": [
      "<activity-alias android:name=\"${applicationId}.QuickLauncher\" android:targetActivity=\"io.github.dohex.nsh.panel.PanelActivity\" android:exported=\"true\"><intent-filter><action android:name=\"android.intent.action.VIEW\" /><category android:name=\"android.intent.category.DEFAULT\" /></intent-filter></activity-alias>"
    ]
  }
}
```

---

## Hybrid Native Java Usage

Native Android code (e.g., background services, alarms, push notifications, or custom `TileService` implementations) can launch panels using the public Java factory `PanelActivity.intent(...)`:

```java
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import io.github.dohex.nsh.panel.PanelActivity;

// Create intent with options:
Intent intent = PanelActivity.intent(context)
    .params("{\"taskId\": 1024, \"action\": \"approve\"}")
    .blur(true)
    .blurRadiusDp(32.0f)
    .dimAmount(0.2f)
    .build();

// Build a PendingIntent for a system notification:
PendingIntent pendingIntent = PendingIntent.getActivity(
    context,
    0,
    intent,
    PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE
);
```

---

## Cross-Platform Fallback Behavior

`nsh-android-panel` is designed for seamless cross-platform development:

- On non-Android targets (macOS, iOS, Linux, Windows, Web, TUI):
  - `Panel.isSupported()` returns `false`.
  - `Panel.isBlurSupported()` returns `false`.
  - `Panel.parseContext(host.params)` returns `null`.
  - `Panel.open(...)` returns `Err(PanelError::Unavailable)` (`ERR_FEATURE_UNAVAILABLE_ON_PLATFORM`).
  - Calls to `close()`, `setBlur()`, `unblur()`, `openMainApp()` no-op safely.
- Desktop applications can continue using standard NSH desktop windows (`nsh/desktop` Window).

---

## Known Development-Mode Limitations

1. **Upstream NSH `dev.rs` Log-Forwarding Weak Reference**:
   - `nsh-platform-android`'s development server agent (`dev.rs`) keeps a process-global `Weak<DevClient>` for log forwarding.
   - When a secondary client (`NshView` in `PanelActivity`) connects to the development server and is subsequently closed/destroyed, log forwarding may temporarily pause until the primary client reconnects. This is an upstream development-mode consideration and does not impact packaged release APKs (`nsh package --target android`).
2. **TSX Dev Host Manifest Merge Scope**:
   - In NSH, running `nsh run --target android` for TSX apps uses a prebuilt development host APK that merges crate AARs and crate metadata while omitting the app's own `nsh.json` `android.application` elements.
   - Downstream `<activity-alias>` entries are active in packaged production APKs (`nsh package --target android`) and pure Rust runs.

---

## Development & Verification

```sh
# Verify byte-reproducible AAR and pure JDK unit tests
./android/build.sh --check

# Verify end-to-end APK packaging & manifest merging
./examples/panel-demo/verify-apk.sh

# Run Rust formatting check
cargo fmt --check
```

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
