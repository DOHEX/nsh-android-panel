import { expect, open, test } from "nsh/test";

const FAKE = "nsh-android-panel";

test("main app launches with panel controls and capability indicators", async () => {
  const app = await open("./App.tsx");
  await app.waitFor("NSH Panel Demo");
  await app.waitFor("Platform Capabilities");
  await app.waitFor("Launch Panel Session");
  await app.waitFor("Received Handoffs");

  expect(app.texts()).toContain("NSH Panel Demo");
  expect(app.texts()).toContain("Open Panel (Blur 32dp)");
  expect(app.texts()).toContain("Open Panel (No Blur)");
});

test("synchronous first-frame routing renders panel overlay when nshPanel context is present", async () => {
  const panelParams = {
    nshPanel: {
      id: "panel-test-session-101",
      source: "processText",
      blurEnabled: true,
      action: "android.intent.action.PROCESS_TEXT",
      text: "highlighted text selection",
      subject: "Sample Subject",
      params: { query: "translate" },
    },
  };

  const app = await open("./App.tsx", { host: { params: panelParams } });

  // Verify first frame routed synchronously to Overlay Panel
  await app.waitFor("Overlay Panel");
  await app.waitFor("Session: panel-test-session-101");
  await app.waitFor("External Intent: android.intent.action.PROCESS_TEXT");
  await app.waitFor('Text: "highlighted text selection"');
  await app.waitFor("Blur Active");

  expect(app.texts()).toContain("Overlay Panel");
  expect(app.texts()).not.toContain("Main Application Host Window");
});

test("panel overlay handles live parameter and blur updates from fake host", async () => {
  const panelParams = {
    nshPanel: {
      id: "panel-live-update-202",
      source: "app",
      blurEnabled: true,
      params: { step: 1 },
    },
  };

  const app = await open("./App.tsx", { host: { params: panelParams } });
  await app.waitFor("Session: panel-live-update-202");
  await app.waitFor('"step":1');

  // Trigger live parameter update via fake host adapter (simulating singleTask onNewIntent)
  await app.fake(FAKE, "emitParamsChange", [{ step: 2, status: "updated" }]);
  await app.waitFor('"step":2');
  expect(app.texts()).toContain('"status":"updated"');

  // Trigger live blur availability toggle (e.g. system battery saver active)
  await app.fake(FAKE, "emitBlurChange", [false]);
  await app.waitFor("No Blur");
  expect(app.texts()).toContain("No Blur");
});

test("panel overlay triggers main app handoff and dismiss controls", async () => {
  const panelParams = {
    nshPanel: {
      id: "panel-handoff-303",
      source: "app",
      blurEnabled: true,
      params: { message: "handoff test payload" },
    },
  };

  const app = await open("./App.tsx", { host: { params: panelParams } });
  await app.waitFor("Session: panel-handoff-303");

  // Press Send to Main App
  await app.press("Send to Main App");

  // Verify handoff was recorded in fake host
  const handoffs = (await app.fake(FAKE, "handoffs")) as any[];
  expect(handoffs.length).toBeGreaterThan(0);
  expect(handoffs[handoffs.length - 1].fromPanelId).toBe("panel-handoff-303");

  // Press Dismiss
  await app.press("Dismiss");
  const state = (await app.fake(FAKE, "state")) as any;
  expect(state.isOpen).toBe(false);
});
