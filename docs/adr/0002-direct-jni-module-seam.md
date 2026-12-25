# 0002. Direct JNI Native Module Seam & Calling Activity Resolution

We expose panel window controls through `#[native_module("nsh-android-panel")]` communicating over JNI with a static Java registry, rather than requiring `NshView.handle` or `host.post`/`host.call` channels.

## Considered Options

- **`host.post` / `NshView.handle`**: Requires downstream apps to add `"capabilities": { "host": true }` in `nsh.json` and manually wire up message routing in custom Java code.
- **Direct JNI via `#[native_module]`**: Provides zero-config integration for downstream apps. Resolves the calling surface's presenting Activity automatically on the Android main thread, falling back to application context for opening new panels.

## Consequences

- The native bridge maintains a `panelId -> WeakReference<PanelActivity>` Java registry, cleared in `onDestroy`, ensuring targeted window control and preventing Activity leaks.
- A single platform seam (`PanelHost`) isolates the platform-independent `Panel` module from the Android JNI adapter, allowing in-memory `FakePanelHost` implementation for headless testing.
