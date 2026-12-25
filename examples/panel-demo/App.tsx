import { host, mount, signal, Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { Window } from "nsh/desktop";
import {
  type OpenMainAppOptions,
  Panel,
  type PanelContext,
  type PanelOptions,
} from "nsh-android-panel";

/**
 * Reusable styled button adhering to NSH design guidelines.
 */
function Button(props: {
  title: string;
  variant?: "primary" | "secondary" | "danger" | "outline";
  onPress: () => void;
}) {
  const variant = props.variant ?? "primary";
  const bgColors = {
    primary: "#2563eb",
    secondary: "#4b5563",
    danger: "#dc2626",
    outline: "transparent",
  };
  const textColors = {
    primary: "#ffffff",
    secondary: "#f9fafb",
    danger: "#ffffff",
    outline: "#2563eb",
  };
  const borders = {
    primary: "none",
    secondary: "none",
    danger: "none",
    outline: "1px solid #2563eb",
  };

  return (
    <BaseButton
      onPress={props.onPress}
      style={{
        backgroundColor: bgColors[variant],
        border: borders[variant],
        borderRadius: 10,
        paddingHorizontal: 16,
        paddingVertical: 10,
        alignItems: "center",
        justifyContent: "center",
      }}
      activeStyle={{ opacity: 0.8 }}
    >
      <Text style={{ fontSize: 14, fontWeight: "600", color: textColors[variant] }}>
        {props.title}
      </Text>
    </BaseButton>
  );
}

/**
 * Transparent Overlay Panel UI
 * Rendered when the Activity is launched as a transparent panel session.
 */
function PanelOverlay(props: { context: PanelContext }) {
  const { context } = props;
  const currentParams = signal(context.params ?? {});
  const blurActive = signal(context.blurEnabled);
  const isClosing = signal(false);

  // Subscribe to live parameter updates (e.g. singleTask re-launch with new intent)
  const stopParams = Panel.onParamsChange((newParams) => {
    currentParams.set(newParams);
  });

  // Subscribe to live blur availability changes (e.g. battery saver mode)
  const stopBlur = Panel.onBlurChange((enabled) => {
    blurActive.set(enabled);
  });

  // Synchronized dismiss animation: smooth unblur then close Activity
  const dismiss = () => {
    if (isClosing()) return;
    isClosing.set(true);
    Panel.unblur(200);
    Panel.close();
  };

  // Main App Handoff: bring main activity to foreground and pass payload
  const handoffToMain = () => {
    const handoffPayload = {
      fromPanelId: context.id,
      timestamp: Date.now(),
      payload: currentParams(),
    };
    Panel.openMainApp({
      params: handoffPayload,
      closePanel: true,
    });
  };

  return (
    <View
      style={{
        flex: 1,
        justifyContent: "flex-end",
        backgroundColor: "rgba(0, 0, 0, 0.4)",
      }}
    >
      {/* Background touch scrim to dismiss */}
      <View
        onPress={dismiss}
        style={{
          position: "absolute",
          top: 0,
          left: 0,
          right: 0,
          bottom: 0,
        }}
      />

      {/* Sheet Panel Container */}
      <View
        style={{
          backgroundColor: "#ffffff",
          borderTopLeftRadius: 24,
          borderTopRightRadius: 24,
          padding: 24,
          paddingBottom: 40,
          gap: 16,
          boxShadow: "0 -4px 20px rgba(0, 0, 0, 0.2)",
        }}
      >
        {/* Drag Handle Indicator */}
        <View style={{ alignItems: "center" }}>
          <View
            style={{
              width: 40,
              height: 4,
              borderRadius: 2,
              backgroundColor: "#d1d5db",
            }}
          />
        </View>

        {/* Panel Header */}
        <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center" }}>
          <View>
            <Text style={{ fontSize: 20, fontWeight: "700", color: "#111827" }}>
              Overlay Panel
            </Text>
            <Text style={{ fontSize: 12, color: "#6b7280" }}>
              Session: {context.id} · Source: {context.source}
            </Text>
          </View>
          <View
            style={{
              backgroundColor: blurActive() ? "#dcfce7" : "#fef3c7",
              paddingHorizontal: 8,
              paddingVertical: 4,
              borderRadius: 6,
            }}
          >
            <Text
              style={{
                fontSize: 11,
                fontWeight: "600",
                color: blurActive() ? "#15803d" : "#b45309",
              }}
            >
              {blurActive() ? "Blur Active" : "No Blur"}
            </Text>
          </View>
        </View>

        {/* Intent Info (when launched via ACTION_PROCESS_TEXT, ACTION_SEND, etc.) */}
        {context.action && (
          <View style={{ backgroundColor: "#f3f4f6", padding: 12, borderRadius: 8, gap: 4 }}>
            <Text style={{ fontSize: 12, fontWeight: "600", color: "#374151" }}>
              External Intent: {context.action}
            </Text>
            {context.text && (
              <Text style={{ fontSize: 13, color: "#1f2937" }}>
                Text: "{context.text}"
              </Text>
            )}
            {context.subject && (
              <Text style={{ fontSize: 12, color: "#4b5563" }}>
                Subject: {context.subject}
              </Text>
            )}
          </View>
        )}

        {/* Dynamic Params Card */}
        <View style={{ backgroundColor: "#f9fafb", padding: 12, borderRadius: 8, gap: 4 }}>
          <Text style={{ fontSize: 12, fontWeight: "600", color: "#4b5563" }}>
            Active Parameters:
          </Text>
          <Text style={{ fontSize: 13, fontFamily: "monospace", color: "#111827" }}>
            {JSON.stringify(currentParams())}
          </Text>
        </View>

        {/* Action Controls */}
        <View style={{ flexDirection: "column", gap: 10 }}>
          <Button
            title="Send to Main App"
            variant="primary"
            onPress={handoffToMain}
          />
          <View style={{ flexDirection: "row", gap: 10 }}>
            <View style={{ flex: 1 }}>
              <Button
                title="Blur 64dp"
                variant="outline"
                onPress={() => Panel.setBlur(64, 250)}
              />
            </View>
            <View style={{ flex: 1 }}>
              <Button
                title="Dismiss"
                variant="danger"
                onPress={dismiss}
              />
            </View>
          </View>
        </View>
      </View>
    </View>
  );
}

/**
 * Main Application UI
 * Rendered when running as the primary activity.
 */
function MainApp() {
  const isSupported = Panel.isSupported();
  const isBlurSupported = Panel.isBlurSupported();
  const receivedHandoffs = signal<any[]>([]);

  // Listen for handoff parameters arriving from panel sessions
  const stopHandoff = Panel.onMainAppHandoff((handoff) => {
    receivedHandoffs.update((list) => [...list, handoff]);
  });

  const openPanelWithBlur = () => {
    Panel.open({
      params: {
        note: "Hello from Main App",
        timestamp: Date.now(),
        count: 1,
      },
      blur: true,
      blurRadiusDp: 32,
      blurInMs: 300,
      blurOutMs: 200,
      dimAmount: 0.1,
    });
  };

  const openPanelNoBlur = () => {
    Panel.open({
      params: {
        note: "Crisp overlay without blur",
        mode: "crisp",
      },
      blur: false,
    });
  };

  const openPanelHeavyBlur = () => {
    Panel.open({
      params: {
        note: "Heavy blur with dark bars",
        intensity: "high",
      },
      blur: true,
      blurRadiusDp: 64,
      statusBarAppearance: "dark",
      navigationBarAppearance: "dark",
      dimAmount: 0.3,
    });
  };

  return (
    <View style={{ flex: 1, backgroundColor: "#f3f4f6", padding: 20, gap: 16 }}>
      {/* Header */}
      <View style={{ gap: 4, paddingTop: 16 }}>
        <Text style={{ fontSize: 24, fontWeight: "700", color: "#111827" }}>
          NSH Panel Demo
        </Text>
        <Text style={{ fontSize: 14, color: "#6b7280" }}>
          Main Application Host Window
        </Text>
      </View>

      {/* Capability Status Card */}
      <View style={{ backgroundColor: "#ffffff", padding: 16, borderRadius: 12, gap: 8 }}>
        <Text style={{ fontSize: 15, fontWeight: "600", color: "#374151" }}>
          Platform Capabilities
        </Text>
        <View style={{ flexDirection: "row", justifyContent: "space-between" }}>
          <Text style={{ fontSize: 13, color: "#6b7280" }}>Overlay Panels:</Text>
          <Text style={{ fontSize: 13, fontWeight: "600", color: isSupported ? "#15803d" : "#b45309" }}>
            {isSupported ? "Supported" : "Not Supported (Fallback)"}
          </Text>
        </View>
        <View style={{ flexDirection: "row", justifyContent: "space-between" }}>
          <Text style={{ fontSize: 13, color: "#6b7280" }}>Cross-Window Blur:</Text>
          <Text style={{ fontSize: 13, fontWeight: "600", color: isBlurSupported ? "#15803d" : "#6b7280" }}>
            {isBlurSupported ? "Supported (API 31+)" : "Unsupported / Disabled"}
          </Text>
        </View>
      </View>

      {/* Panel Launch Triggers */}
      <View style={{ backgroundColor: "#ffffff", padding: 16, borderRadius: 12, gap: 12 }}>
        <Text style={{ fontSize: 15, fontWeight: "600", color: "#374151" }}>
          Launch Panel Session
        </Text>
        <Button
          title="Open Panel (Blur 32dp)"
          variant="primary"
          onPress={openPanelWithBlur}
        />
        <Button
          title="Open Panel (No Blur)"
          variant="secondary"
          onPress={openPanelNoBlur}
        />
        <Button
          title="Open Panel (Heavy Blur 64dp + Dim)"
          variant="outline"
          onPress={openPanelHeavyBlur}
        />
      </View>

      {/* Main App Handoff Receiver Card */}
      <View style={{ backgroundColor: "#ffffff", padding: 16, borderRadius: 12, gap: 8, flex: 1 }}>
        <View style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center" }}>
          <Text style={{ fontSize: 15, fontWeight: "600", color: "#374151" }}>
            Received Handoffs
          </Text>
          <Text style={{ fontSize: 12, color: "#6b7280" }}>
            Total: {receivedHandoffs().length}
          </Text>
        </View>
        {receivedHandoffs().length === 0 ? (
          <Text style={{ fontSize: 13, color: "#9ca3af", fontStyle: "italic" }}>
            No handoffs received yet. Open a panel and tap "Send to Main App".
          </Text>
        ) : (
          <View style={{ gap: 8 }}>
            {receivedHandoffs().map((h, i) => (
              <View
                key={i}
                style={{
                  backgroundColor: "#f9fafb",
                  padding: 10,
                  borderRadius: 6,
                  borderLeft: "3px solid #2563eb",
                }}
              >
                <Text style={{ fontSize: 12, fontFamily: "monospace", color: "#1f2937" }}>
                  {JSON.stringify(h)}
                </Text>
              </View>
            ))}
          </View>
        )}
      </View>
    </View>
  );
}

/**
 * Root Entry Point
 * Synchronously checks host.params on the first frame to route to Panel or Main App.
 */
export function App() {
  const panelContext = Panel.parseContext(host.params);
  if (panelContext) {
    return <PanelOverlay context={panelContext} />;
  }
  return <MainApp />;
}

mount(() => <Window id="main">{App}</Window>);
