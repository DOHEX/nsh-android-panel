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
        testDpToPxMath();
        testAnimatorMath();
        testOptionNormalizationAndClamping();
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

    private static void testDpToPxMath() {
        // Density 1.0 (mdpi): 32dp -> 32px
        check("1.0 density 32dp -> 32px", PanelOptionsHelper.dpToPx(32.0f, 1.0f) == 32);
        // Density 2.0 (xhdpi): 32dp -> 64px
        check("2.0 density 32dp -> 64px", PanelOptionsHelper.dpToPx(32.0f, 2.0f) == 64);
        // Density 2.625 (xxhdpi-ish): 32dp -> 84px (32 * 2.625 = 84.0)
        check("2.625 density 32dp -> 84px", PanelOptionsHelper.dpToPx(32.0f, 2.625f) == 84);
        // Density 3.0 (xxhdpi): 32dp -> 96px
        check("3.0 density 32dp -> 96px", PanelOptionsHelper.dpToPx(32.0f, 3.0f) == 96);
        // Density 3.5: 10dp -> 35px
        check("3.5 density 10dp -> 35px", PanelOptionsHelper.dpToPx(10.0f, 3.5f) == 35);
        // Rounding: 10.4 * 2.0 = 20.8 -> 21px
        check("rounding up 10.4 * 2.0 -> 21px", PanelOptionsHelper.dpToPx(10.4f, 2.0f) == 21);
        // Zero dp -> 0px
        check("0 dp -> 0px", PanelOptionsHelper.dpToPx(0.0f, 2.0f) == 0);
        // Negative dp -> clamped to 0px
        check("negative dp clamped to 0px", PanelOptionsHelper.dpToPx(-16.0f, 2.0f) == 0);
        // NaN dp -> clamped to 0px
        check("NaN dp clamped to 0px", PanelOptionsHelper.dpToPx(Float.NaN, 2.0f) == 0);
        // Zero or negative density -> 0px
        check("0 density -> 0px", PanelOptionsHelper.dpToPx(32.0f, 0.0f) == 0);
        check("negative density -> 0px", PanelOptionsHelper.dpToPx(32.0f, -1.0f) == 0);

        // Reverse pxToDp
        check("64px at 2.0 density -> 32.0dp", Math.abs(PanelOptionsHelper.pxToDp(64, 2.0f) - 32.0f) < 0.001f);
        check("0px at 2.0 density -> 0.0dp", PanelOptionsHelper.pxToDp(0, 2.0f) == 0.0f);
        check("negative px -> 0.0dp", PanelOptionsHelper.pxToDp(-10, 2.0f) == 0.0f);
        check("invalid density pxToDp -> 0.0dp", PanelOptionsHelper.pxToDp(64, 0.0f) == 0.0f);
    }

    private static void testAnimatorMath() {
        // Interpolation from 0 to 64
        check("fraction 0.0 -> from", PanelOptionsHelper.interpolateBlurRadius(0, 64, 0.0f) == 0);
        check("fraction 0.5 -> midpoint 32", PanelOptionsHelper.interpolateBlurRadius(0, 64, 0.5f) == 32);
        check("fraction 1.0 -> to", PanelOptionsHelper.interpolateBlurRadius(0, 64, 1.0f) == 64);
        check("fraction 0.25 -> 16", PanelOptionsHelper.interpolateBlurRadius(0, 64, 0.25f) == 16);
        check("fraction 0.75 -> 48", PanelOptionsHelper.interpolateBlurRadius(0, 64, 0.75f) == 48);

        // Clamping fraction out of bounds
        check("fraction < 0.0 clamped to from", PanelOptionsHelper.interpolateBlurRadius(0, 64, -0.5f) == 0);
        check("fraction > 1.0 clamped to to", PanelOptionsHelper.interpolateBlurRadius(0, 64, 1.5f) == 64);
        check("NaN fraction clamped to from", PanelOptionsHelper.interpolateBlurRadius(0, 64, Float.NaN) == 0);

        // Reverse direction from 64 to 0
        check("reverse fraction 0.5 -> 32", PanelOptionsHelper.interpolateBlurRadius(64, 0, 0.5f) == 32);
        check("reverse fraction 1.0 -> 0", PanelOptionsHelper.interpolateBlurRadius(64, 0, 1.0f) == 0);

        // calculateAnimationFraction
        check("elapsed 0 / 300 -> 0.0", PanelOptionsHelper.calculateAnimationFraction(0, 300) == 0.0f);
        check("elapsed 150 / 300 -> 0.5", Math.abs(PanelOptionsHelper.calculateAnimationFraction(150, 300) - 0.5f) < 0.001f);
        check("elapsed 300 / 300 -> 1.0", PanelOptionsHelper.calculateAnimationFraction(300, 300) == 1.0f);
        check("elapsed 450 / 300 clamped -> 1.0", PanelOptionsHelper.calculateAnimationFraction(450, 300) == 1.0f);
        check("elapsed < 0 clamped -> 0.0", PanelOptionsHelper.calculateAnimationFraction(-50, 300) == 0.0f);
        check("duration <= 0 -> 1.0 immediately", PanelOptionsHelper.calculateAnimationFraction(10, 0) == 1.0f);
    }

    private static void testOptionNormalizationAndClamping() {
        // Blur radius clamping
        check("positive radius preserved", PanelOptionsHelper.clampBlurRadius(40.0f) == 40.0f);
        check("negative radius clamped to 0", PanelOptionsHelper.clampBlurRadius(-5.0f) == 0.0f);
        check("NaN radius clamped to 0", PanelOptionsHelper.clampBlurRadius(Float.NaN) == 0.0f);

        // Duration clamping
        check("positive duration preserved", PanelOptionsHelper.clampDuration(300) == 300);
        check("negative duration clamped to 0", PanelOptionsHelper.clampDuration(-100) == 0);

        // Dim amount clamping
        check("dim amount in range", PanelOptionsHelper.clampDimAmount(0.5f) == 0.5f);
        check("dim amount negative clamped to 0.0", PanelOptionsHelper.clampDimAmount(-0.2f) == 0.0f);
        check("dim amount > 1 clamped to 1.0", PanelOptionsHelper.clampDimAmount(1.2f) == 1.0f);
        check("dim amount NaN clamped to 0.0", PanelOptionsHelper.clampDimAmount(Float.NaN) == 0.0f);

        // Bar appearance normalization
        check("light appearance normalized", "light".equals(PanelOptionsHelper.normalizeBarAppearance("light")));
        check("dark appearance normalized", "dark".equals(PanelOptionsHelper.normalizeBarAppearance("dark")));
        check("auto appearance normalized", "auto".equals(PanelOptionsHelper.normalizeBarAppearance("auto")));
        check("unknown appearance falls back to auto", "auto".equals(PanelOptionsHelper.normalizeBarAppearance("transparent")));
        check("null appearance falls back to auto", "auto".equals(PanelOptionsHelper.normalizeBarAppearance(null)));

        // Soft input mode normalization
        check("adjustResize normalized", "adjustResize".equals(PanelOptionsHelper.normalizeSoftInputMode("adjustResize")));
        check("adjustPan normalized", "adjustPan".equals(PanelOptionsHelper.normalizeSoftInputMode("adjustPan")));
        check("adjustNothing normalized", "adjustNothing".equals(PanelOptionsHelper.normalizeSoftInputMode("adjustNothing")));
        check("unknown soft input mode falls back to adjustResize", "adjustResize".equals(PanelOptionsHelper.normalizeSoftInputMode("stateAlwaysHidden")));
        check("null soft input mode falls back to adjustResize", "adjustResize".equals(PanelOptionsHelper.normalizeSoftInputMode(null)));
    }
}
