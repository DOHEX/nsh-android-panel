# 0001. Transparent Overlay Activity Host & Deterministic AAR

We host transparent overlay panels inside a standard translucent Android Activity (`PanelActivity`) packaged as a deterministic AAR declared in crate metadata, rather than using `TYPE_APPLICATION_OVERLAY` system alert windows or requiring downstream Gradle/Java setup.

## Considered Options

- **`WindowManager.addView` with `TYPE_APPLICATION_OVERLAY`**: Requires `android.permission.SYSTEM_ALERT_WINDOW` ("Draw over other apps") user prompt in system settings, which breaks zero-permission apps and user trust.
- **Translucent Activity via deterministic AAR**: Runs in the host app's own process, uses normal Activity lifecycle and window tokens, requires zero special permissions, and links deterministically with `aapt2`.

## Consequences

- Panel Activities require an isolated task (`taskAffinity="${applicationId}.panel"`, `launchMode="singleTask"`, `excludeFromRecents="true"`) to avoid disrupting the main app task stack.
- The AAR must be byte-reproducible and compiled against API 26 with `android.jar`, verified via `./android/build.sh --check`.
