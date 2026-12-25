# 0003. Single-Entry Dispatch & Namespaced Panel Context

We load the host app's standard entry (`App.tsx` or `src/lib.rs`) across both main and panel Activities, injecting structured metadata under one reserved namespace key (`nshPanel`), rather than requiring separate app entries or URL route hacks.

## Considered Options

- **Multiple app entries / separate bundles**: Requires complex packaging configuration, duplicate code bundles, and separate dev-server ports.
- **Single entry with `nshPanel` context**: Uses the existing NSH entry pipeline (`loadAssetBundle`, `connectDevServer`, or `runRustApp`). Downstream apps synchronously inspect `Panel.parseContext(host.params)` (or `Panel::current()`) on the very first frame to choose whether to render the panel overlay or the main window.

## Consequences

- First-frame context routing prevents UI flash or double rendering.
- Caller-provided parameters are isolated under `nshPanel.params`, preventing collision with framework metadata or other plugins.
