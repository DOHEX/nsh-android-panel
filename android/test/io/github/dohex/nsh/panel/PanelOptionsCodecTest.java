package io.github.dohex.nsh.panel;

import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Pure-JDK tests for {@link PanelOptionsCodec}.
 */
public final class PanelOptionsCodecTest {
    public static void main(String[] args) {
        testDefaults();
        testOptionsRoundTrip();
        testNumericClamping();
        testMalformedAndAbsentJson();
        testSourceNormalizationAndExplicitNullParams();
        testNamespaceIsolation();
        testJsonEscapingAndUnicodeRoundTrip();
        testLaunchModePrecedence();
        testDevServerUrlResolution();
        System.out.println("PanelOptionsCodecTest: ok");
    }

    private static void testDefaults() {
        PanelOptionsCodec.Options opts = PanelOptionsCodec.Options.defaults();
        check("default blur true", opts.blur);
        check("default blurRadiusDp 32", opts.blurRadiusDp == 32.0f);
        check("default blurInMs 300", opts.blurInMs == 300);
        check("default blurOutMs 200", opts.blurOutMs == 200);
        check("default dimAmount 0", opts.dimAmount == 0.0f);
        check("default statusBarAppearance auto", "auto".equals(opts.statusBarAppearance));
        check("default navigationBarAppearance auto", "auto".equals(opts.navigationBarAppearance));
        check("default softInputMode adjustResize", "adjustResize".equals(opts.softInputMode));
        check("default showWhenLocked false", !opts.showWhenLocked);
        check("default closeOnStop false", !opts.closeOnStop);
        check("default systemTransition false", !opts.systemTransition);
        check("default devServerUrl null", opts.devServerUrl == null);
    }

    private static void testOptionsRoundTrip() {
        PanelOptionsCodec.Options original = new PanelOptionsCodec.Options(
                false,
                18.5f,
                120,
                80,
                0.35f,
                "light",
                "dark",
                "adjustPan",
                true,
                true,
                true,
                "ws://10.0.2.2:8790/ws");
        String encoded = PanelOptionsCodec.encodeOptionsJson(original);
        PanelOptionsCodec.Options decoded = PanelOptionsCodec.decodeOptionsJson(encoded);
        check("round-trip blur", decoded.blur == original.blur);
        check("round-trip blurRadiusDp", Math.abs(decoded.blurRadiusDp - 18.5f) < 1e-4f);
        check("round-trip blurInMs", decoded.blurInMs == 120);
        check("round-trip blurOutMs", decoded.blurOutMs == 80);
        check("round-trip dimAmount", Math.abs(decoded.dimAmount - 0.35f) < 1e-4f);
        check("round-trip statusBarAppearance", "light".equals(decoded.statusBarAppearance));
        check("round-trip navigationBarAppearance", "dark".equals(decoded.navigationBarAppearance));
        check("round-trip softInputMode", "adjustPan".equals(decoded.softInputMode));
        check("round-trip showWhenLocked", decoded.showWhenLocked);
        check("round-trip closeOnStop", decoded.closeOnStop);
        check("round-trip systemTransition", decoded.systemTransition);
        check("round-trip devServerUrl", "ws://10.0.2.2:8790/ws".equals(decoded.devServerUrl));
    }

    private static void testNumericClamping() {
        PanelOptionsCodec.Options low = new PanelOptionsCodec.Options(
                true, -12.0f, -50, -1, -0.4f, null, "  ", "", false, false, false, "   ");
        check("negative blurRadiusDp clamped to 0", low.blurRadiusDp == 0.0f);
        check("negative blurInMs clamped to 0", low.blurInMs == 0);
        check("negative blurOutMs clamped to 0", low.blurOutMs == 0);
        check("negative dimAmount clamped to 0", low.dimAmount == 0.0f);
        check("null statusBarAppearance defaults to auto", "auto".equals(low.statusBarAppearance));
        check("blank navigationBarAppearance defaults to auto", "auto".equals(low.navigationBarAppearance));
        check("empty softInputMode defaults to adjustResize", "adjustResize".equals(low.softInputMode));
        check("blank devServerUrl normalized to null", low.devServerUrl == null);

        PanelOptionsCodec.Options high = new PanelOptionsCodec.Options(
                true, Float.NaN, 10, 20, 2.5f, "auto", "auto", "adjustNothing", false, false, false, null);
        check("NaN blurRadiusDp clamped to 0", high.blurRadiusDp == 0.0f);
        check("dimAmount > 1 clamped to 1", high.dimAmount == 1.0f);

        PanelOptionsCodec.Options inf = new PanelOptionsCodec.Options(
                true, Float.POSITIVE_INFINITY, 10, 20, Float.NEGATIVE_INFINITY,
                "auto", "auto", "adjustResize", false, false, false, null);
        check("Inf blurRadiusDp clamped to 0", inf.blurRadiusDp == 0.0f);
        check("-Inf dimAmount clamped to 0", inf.dimAmount == 0.0f);

        PanelOptionsCodec.Options jsonClamped = PanelOptionsCodec.decodeOptionsJson(
                "{\"blurRadiusDp\":-5,\"dimAmount\":1.8,\"blurInMs\":-9,\"blurOutMs\":\"bad\"}");
        check("JSON negative blurRadiusDp clamped", jsonClamped.blurRadiusDp == 0.0f);
        check("JSON dimAmount > 1 clamped", jsonClamped.dimAmount == 1.0f);
        check("JSON negative blurInMs clamped", jsonClamped.blurInMs == 0);
        check("JSON wrong type blurOutMs keeps default", jsonClamped.blurOutMs == 200);
    }

    private static void testMalformedAndAbsentJson() {
        PanelOptionsCodec.LaunchPayload empty = PanelOptionsCodec.decodeLaunch(null, null, null);
        check("default source is inApp", "inApp".equals(empty.source));
        check("absent params hasParams false", !empty.hasParams);
        check("absent params value null", empty.params == null);
        check("absent options default blur", empty.options.blur);

        PanelOptionsCodec.LaunchPayload bad = PanelOptionsCodec.decodeLaunch("   ", "{broken", "[1,2,3]");
        check("blank source defaults to inApp", "inApp".equals(bad.source));
        check("malformed params treated as absent", !bad.hasParams);
        check("malformed options falls back to defaults", bad.options.blurRadiusDp == 32.0f);
    }

    private static void testSourceNormalizationAndExplicitNullParams() {
        PanelOptionsCodec.LaunchPayload explicitNull = PanelOptionsCodec.decodeLaunch("share", "null", "{}");
        check("source preserved", "share".equals(explicitNull.source));
        check("explicit null sets hasParams true", explicitNull.hasParams);
        check("explicit null keeps value null", explicitNull.params == null);

        Map<String, Object> hostParams = PanelOptionsCodec.buildHostParams("panel-5", explicitNull, true);
        @SuppressWarnings("unchecked")
        Map<String, Object> ns = (Map<String, Object>) hostParams.get(PanelOptionsCodec.PANEL_NAMESPACE_KEY);
        check("nshPanel contains explicit params key", ns.containsKey("params"));
        check("nshPanel params value is null", ns.get("params") == null);
        String json = PanelOptionsCodec.stringifyJson(hostParams);
        check("serialized hostParams contains explicit null params: " + json,
                json.contains("\"params\":null"));
    }

    private static void testNamespaceIsolation() {
        String spoofParams = "{\"id\":\"spoof\",\"source\":\"fake\",\"blurEnabled\":false,\"nshPanel\":{\"x\":1},\"query\":\"rust\"}";
        PanelOptionsCodec.LaunchPayload launch = PanelOptionsCodec.decodeLaunch("inApp", spoofParams, null);
        check("hasParams true", launch.hasParams);

        Map<String, Object> hostParams = PanelOptionsCodec.buildHostParams("panel-42", launch, true);
        check("root has only nshPanel key", hostParams.size() == 1 && hostParams.containsKey("nshPanel"));

        @SuppressWarnings("unchecked")
        Map<String, Object> ns = (Map<String, Object>) hostParams.get("nshPanel");
        check("framework id preserved", "panel-42".equals(ns.get("id")));
        check("framework source preserved", "inApp".equals(ns.get("source")));
        check("framework blurEnabled preserved", Boolean.TRUE.equals(ns.get("blurEnabled")));

        @SuppressWarnings("unchecked")
        Map<String, Object> nested = (Map<String, Object>) ns.get("params");
        check("caller id isolated inside params", "spoof".equals(nested.get("id")));
        check("caller query isolated inside params", "rust".equals(nested.get("query")));
        check("caller nshPanel isolated inside params", nested.get("nshPanel") instanceof Map);
    }

    private static void testJsonEscapingAndUnicodeRoundTrip() {
        Map<String, Object> obj = new LinkedHashMap<>();
        obj.put("text", "Hi \"Ada\"\n\\/\b\f\r\t\u0001 中文 🚀");
        obj.put("int", 42L);
        obj.put("neg", -7L);
        obj.put("dbl", 1.25);
        obj.put("boolT", Boolean.TRUE);
        obj.put("boolF", Boolean.FALSE);
        obj.put("nil", null);
        obj.put("list", Arrays.asList("a", 2L, Boolean.TRUE, null));
        obj.put("nan", Double.NaN);

        String json = PanelOptionsCodec.stringifyJson(obj);
        @SuppressWarnings("unchecked")
        Map<String, Object> parsed = (Map<String, Object>) PanelOptionsCodec.parseJson(json);
        check("text round-trips with escapes and unicode",
                "Hi \"Ada\"\n\\/\b\f\r\t\u0001 中文 🚀".equals(parsed.get("text")));
        check("int round-trips", Long.valueOf(42L).equals(parsed.get("int")));
        check("neg round-trips", Long.valueOf(-7L).equals(parsed.get("neg")));
        check("dbl round-trips", Double.valueOf(1.25).equals(parsed.get("dbl")));
        check("boolT round-trips", Boolean.TRUE.equals(parsed.get("boolT")));
        check("boolF round-trips", Boolean.FALSE.equals(parsed.get("boolF")));
        check("nil round-trips", parsed.containsKey("nil") && parsed.get("nil") == null);
        check("nan serializes as null", parsed.containsKey("nan") && parsed.get("nan") == null);

        @SuppressWarnings("unchecked")
        List<Object> list = (List<Object>) parsed.get("list");
        check("list length", list.size() == 4);
        check("list element 0", "a".equals(list.get(0)));
        check("list element 1", Long.valueOf(2L).equals(list.get(1)));
        check("list element 2", Boolean.TRUE.equals(list.get(2)));
        check("list element 3", list.get(3) == null);

        check("unicode escape parses", "A".equals(PanelOptionsCodec.parseJson("\"\\u0041\"")));
        check("surrogate pair parses", "\uD83D\uDE80".equals(PanelOptionsCodec.parseJson("\"\\uD83D\\uDE80\"")));
        checkThrows("trailing garbage rejected", () -> PanelOptionsCodec.parseJson("{} garbage"));
        checkThrows("unterminated string rejected", () -> PanelOptionsCodec.parseJson("\"abc"));
    }

    private static void testLaunchModePrecedence() {
        check("rust wins when both true",
                PanelOptionsCodec.resolveLaunchMode(true, true) == PanelOptionsCodec.LaunchMode.RUST_APP);
        check("rust wins when no asset bundle",
                PanelOptionsCodec.resolveLaunchMode(true, false) == PanelOptionsCodec.LaunchMode.RUST_APP);
        check("asset bundle when not rust and assets present",
                PanelOptionsCodec.resolveLaunchMode(false, true) == PanelOptionsCodec.LaunchMode.ASSET_BUNDLE);
        check("dev server when neither rust nor assets",
                PanelOptionsCodec.resolveLaunchMode(false, false) == PanelOptionsCodec.LaunchMode.DEV_SERVER);
    }

    private static void testDevServerUrlResolution() {
        check("null uses default",
                PanelOptionsCodec.DEFAULT_DEV_SERVER_URL.equals(PanelOptionsCodec.resolveDevServerUrl(null)));
        check("blank uses default",
                PanelOptionsCodec.DEFAULT_DEV_SERVER_URL.equals(PanelOptionsCodec.resolveDevServerUrl("   ")));
        check("configured url trimmed and preserved",
                "ws://192.168.1.5:9000/ws".equals(PanelOptionsCodec.resolveDevServerUrl("  ws://192.168.1.5:9000/ws  ")));
    }

    private static void check(String what, boolean ok) {
        if (!ok) {
            throw new AssertionError(what);
        }
    }

    private static void checkThrows(String what, Runnable action) {
        try {
            action.run();
        } catch (IllegalArgumentException expected) {
            return;
        }
        throw new AssertionError("expected IllegalArgumentException: " + what);
    }
}
