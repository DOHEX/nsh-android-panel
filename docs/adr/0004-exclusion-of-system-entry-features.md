# 0004. Exclusion of System Entry Features in Favor of `<activity-alias>` & Intent Extra Contract

We publish a stable `PanelActivity` class name, Java `PanelActivity.intent(...)` factory, and basic text extra extraction rather than providing Cargo features for `tile`, `share`, or `process-text`.

## Considered Options

- **Built-in Cargo features (`tile`, `share`, `process-text`)**: Would bloat crate manifests with opinionated service implementations, fixed labels, and rigid icons that downstream apps would want to customize anyway.
- **Stable Intent contract & `<activity-alias>` declarations**: Downstream apps declare their own `<activity-alias>` tags in `nsh.json` pointing to `io.github.dohex.nsh.panel.PanelActivity`, supplying their own filters, icons, and labels with zero Java code. Hybrid native Java code (e.g. notifications, tiles, background services) can launch panels via `PanelActivity.intent(context, options)`.

## Consequences

- No external entry-point code needs to be maintained in the core crate.
- Standard plain-text intent extras (`EXTRA_PROCESS_TEXT`, `EXTRA_TEXT`, `EXTRA_SUBJECT`) are automatically extracted into `PanelContext.text` and `PanelContext.subject`.
