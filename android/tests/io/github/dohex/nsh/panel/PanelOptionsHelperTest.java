package io.github.dohex.nsh.panel;

import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Pure JDK unit tests verifying {@link PanelOptionsHelper} option parsing,
 * dimAmount clamping, defaults, namespaced context formatting, and JSON round-trip.
 */
public final class PanelOptionsHelperTest {

    private static void check(String description, boolean condition) {
        if (!condition) {
            throw new AssertionError("assertion failed: " + description);
        }
    }

    public static void main(String[] args) {
        testDefaultOptions();
        testOptionsParsingAndClamping();
        testContextMapGeneration();
        testContextJsonGeneration();
        testJsonRoundTrip();
        System.out.println("PanelOptionsHelperTest: all checks passed.");
    }

    private static void testDefaultOptions() {
        PanelOptionsHelper.Options options = PanelOptionsHelper.parseOptions(null);
        check("default blur is true", options.blur == true);
        check("default blurRadiusDp is 32.0", options.blurRadiusDp == 32.0f);
        check("default blurInMs is 300", options.blurInMs == 300);
        check("default blurOutMs is 200", options.blurOutMs == 200);
        check("default dimAmount is 0.0", options.dimAmount == 0.0f);
        check("default statusBarAppearance is auto", "auto".equals(options.statusBarAppearance));
        check("default navigationBarAppearance is auto", "auto".equals(options.navigationBarAppearance));
        check("default softInputMode is adjustResize", "adjustResize".equals(options.softInputMode));
        check("default showWhenLocked is false", options.showWhenLocked == false);
        check("default closeOnStop is false", options.closeOnStop == false);
        check("default systemTransition is false", options.systemTransition == false);
        check("default devServerUrl is null", options.devServerUrl == null);
        check("default params is null", options.params == null);
    }

    private static void testOptionsParsingAndClamping() {
        String json = "{"
                + "\"blur\":false,"
                + "\"blurRadiusDp\":48.5,"
                + "\"blurInMs\":400,"
                + "\"blurOutMs\":250,"
                + "\"dimAmount\":1.5," // out of bounds, should clamp to 1.0
                + "\"statusBarAppearance\":\"light\","
                + "\"navigationBarAppearance\":\"dark\","
                + "\"softInputMode\":\"adjustPan\","
                + "\"showWhenLocked\":true,"
                + "\"closeOnStop\":true,"
                + "\"systemTransition\":true,"
                + "\"devServerUrl\":\"ws://10.0.2.2:8790/ws\","
                + "\"params\":{\"user\":\"alice\",\"count\":3}"
                + "}";

        PanelOptionsHelper.Options options = PanelOptionsHelper.parseOptions(json);
        check("parsed blur is false", options.blur == false);
        check("parsed blurRadiusDp is 48.5", Math.abs(options.blurRadiusDp - 48.5f) < 0.001f);
        check("parsed blurInMs is 400", options.blurInMs == 400);
        check("parsed blurOutMs is 250", options.blurOutMs == 250);
        check("clamped dimAmount is 1.0", options.dimAmount == 1.0f);
        check("parsed statusBarAppearance is light", "light".equals(options.statusBarAppearance));
        check("parsed navigationBarAppearance is dark", "dark".equals(options.navigationBarAppearance));
        check("parsed softInputMode is adjustPan", "adjustPan".equals(options.softInputMode));
        check("parsed showWhenLocked is true", options.showWhenLocked == true);
        check("parsed closeOnStop is true", options.closeOnStop == true);
        check("parsed systemTransition is true", options.systemTransition == true);
        check("parsed devServerUrl matches", "ws://10.0.2.2:8790/ws".equals(options.devServerUrl));
        check("parsed params is not null", options.params instanceof Map);

        // Test negative dim amount clamped to 0.0
        String negDim = "{\"dimAmount\":-0.8}";
        PanelOptionsHelper.Options negOptions = PanelOptionsHelper.parseOptions(negDim);
        check("negative dimAmount clamped to 0.0", negOptions.dimAmount == 0.0f);
    }

    @SuppressWarnings("unchecked")
    private static void testContextMapGeneration() {
        Map<String, Object> params = new LinkedHashMap<>();
        params.put("foo", "bar");

        Map<String, Object> contextRoot = PanelOptionsHelper.buildContextMap(
                "panel-101",
                "notification",
                true,
                "android.intent.action.VIEW",
                "hello text",
                "test subject",
                params
        );

        check("root has nshPanel key", contextRoot.containsKey("nshPanel"));
        Map<String, Object> panelContext = (Map<String, Object>) contextRoot.get("nshPanel");
        check("id matches", "panel-101".equals(panelContext.get("id")));
        check("source matches", "notification".equals(panelContext.get("source")));
        check("blurEnabled matches", Boolean.TRUE.equals(panelContext.get("blurEnabled")));
        check("action matches", "android.intent.action.VIEW".equals(panelContext.get("action")));
        check("text matches", "hello text".equals(panelContext.get("text")));
        check("subject matches", "test subject".equals(panelContext.get("subject")));
        check("params matches", params.equals(panelContext.get("params")));
    }

    private static void testContextJsonGeneration() {
        String json = PanelOptionsHelper.buildContextJson(
                "panel-202",
                "app",
                true,
                null,
                null,
                null,
                "{\"key\":\"val\"}"
        );

        check("contains nshPanel", json.contains("\"nshPanel\""));
        check("contains panel-202", json.contains("\"panel-202\""));
        check("contains app", json.contains("\"app\""));
        check("contains blurEnabled:true", json.contains("\"blurEnabled\":true"));
    }

    private static void testJsonRoundTrip() {
        Map<String, Object> map = new LinkedHashMap<>();
        map.put("str", "value with \"quotes\" and \n newlines");
        map.put("num", 42);
        map.put("bool", true);
        map.put("nil", null);

        String json = PanelOptionsHelper.toJson(map);
        Object parsed = PanelOptionsHelper.parseJson(json);
        check("parsed is map", parsed instanceof Map);

        @SuppressWarnings("unchecked")
        Map<String, Object> parsedMap = (Map<String, Object>) parsed;
        check("str value preserved", "value with \"quotes\" and \n newlines".equals(parsedMap.get("str")));
        check("num value preserved", ((Number) parsedMap.get("num")).intValue() == 42);
        check("bool value preserved", Boolean.TRUE.equals(parsedMap.get("bool")));
        check("nil value is null", parsedMap.get("nil") == null);
    }
}
