package io.github.dohex.nsh.panel;

import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Pure JDK unit tests verifying stable external Intent contract construction,
 * ACTION_PROCESS_TEXT and ACTION_SEND payload extraction, malformed/absent extra handling,
 * source attribution, and re-launch payload isolation without prior session leakage.
 */
public final class PanelExternalIntentTest {

    private static void check(String description, boolean condition) {
        if (!condition) {
            throw new AssertionError("assertion failed: " + description);
        }
    }

    public static void main(String[] args) {
        testContractConstants();
        testContractIntentConstruction();
        testProcessTextPayloadExtraction();
        testSendPayloadExtraction();
        testMalformedAndAbsentExtras();
        testSourceAttributionRules();
        testRelaunchPayloadIsolation();
        System.out.println("PanelExternalIntentTest: all checks passed.");
    }

    private static void testContractConstants() {
        check("EXTRA_SOURCE constant matches contract",
                "io.github.dohex.nsh.panel.SOURCE".equals(PanelOptionsHelper.EXTRA_SOURCE));
        check("EXTRA_PARAMS_JSON constant matches contract",
                "io.github.dohex.nsh.panel.PARAMS_JSON".equals(PanelOptionsHelper.EXTRA_PARAMS_JSON));
        check("EXTRA_OPTIONS_JSON constant matches contract",
                "io.github.dohex.nsh.panel.OPTIONS_JSON".equals(PanelOptionsHelper.EXTRA_OPTIONS_JSON));
        check("EXTRA_PANEL_ID constant matches contract",
                "io.github.dohex.nsh.panel.PANEL_ID".equals(PanelOptionsHelper.EXTRA_PANEL_ID));
        check("EXTRA_DEV_SERVER_URL constant matches contract",
                "io.github.dohex.nsh.panel.DEV_SERVER_URL".equals(PanelOptionsHelper.EXTRA_DEV_SERVER_URL));

        check("ACTION_PROCESS_TEXT constant matches Android platform",
                "android.intent.action.PROCESS_TEXT".equals(PanelOptionsHelper.ACTION_PROCESS_TEXT));
        check("ACTION_SEND constant matches Android platform",
                "android.intent.action.SEND".equals(PanelOptionsHelper.ACTION_SEND));
        check("EXTRA_PROCESS_TEXT constant matches Android platform",
                "android.intent.extra.PROCESS_TEXT".equals(PanelOptionsHelper.EXTRA_PROCESS_TEXT));
        check("EXTRA_TEXT constant matches Android platform",
                "android.intent.extra.TEXT".equals(PanelOptionsHelper.EXTRA_TEXT));
        check("EXTRA_SUBJECT constant matches Android platform",
                "android.intent.extra.SUBJECT".equals(PanelOptionsHelper.EXTRA_SUBJECT));
    }

    private static void testContractIntentConstruction() {
        // 1. Full contract construction (source, paramsJson, optionsJson)
        PanelOptionsHelper.ContractIntent fullIntent = PanelOptionsHelper.buildContractIntent(
                "alias",
                "{\"query\":\"search term\"}",
                "{\"blur\":true,\"blurRadiusDp\":48.0}"
        );
        check("fullIntent has source extra",
                "alias".equals(fullIntent.getExtra(PanelOptionsHelper.EXTRA_SOURCE)));
        check("fullIntent has paramsJson extra",
                "{\"query\":\"search term\"}".equals(fullIntent.getExtra(PanelOptionsHelper.EXTRA_PARAMS_JSON)));
        check("fullIntent has optionsJson extra",
                "{\"blur\":true,\"blurRadiusDp\":48.0}".equals(fullIntent.getExtra(PanelOptionsHelper.EXTRA_OPTIONS_JSON)));

        // 2. Options only
        PanelOptionsHelper.ContractIntent optionsOnly = PanelOptionsHelper.buildContractIntent("{\"blur\":false}");
        check("optionsOnly has optionsJson extra",
                "{\"blur\":false}".equals(optionsOnly.getExtra(PanelOptionsHelper.EXTRA_OPTIONS_JSON)));
        check("optionsOnly does not have source extra",
                !optionsOnly.hasExtra(PanelOptionsHelper.EXTRA_SOURCE));
        check("optionsOnly does not have paramsJson extra",
                !optionsOnly.hasExtra(PanelOptionsHelper.EXTRA_PARAMS_JSON));

        // 3. Params and options
        PanelOptionsHelper.ContractIntent paramsAndOptions = PanelOptionsHelper.buildContractIntent(
                "{\"item\":\"test\"}",
                "{\"dimAmount\":0.5}"
        );
        check("paramsAndOptions has paramsJson",
                "{\"item\":\"test\"}".equals(paramsAndOptions.getExtra(PanelOptionsHelper.EXTRA_PARAMS_JSON)));
        check("paramsAndOptions has optionsJson",
                "{\"dimAmount\":0.5}".equals(paramsAndOptions.getExtra(PanelOptionsHelper.EXTRA_OPTIONS_JSON)));
        check("paramsAndOptions has no source",
                !paramsAndOptions.hasExtra(PanelOptionsHelper.EXTRA_SOURCE));

        // 4. Null arguments are omitted
        PanelOptionsHelper.ContractIntent nullArgs = PanelOptionsHelper.buildContractIntent(null, null, null);
        check("nullArgs has empty extras", nullArgs.getExtras().isEmpty());
    }

    @SuppressWarnings("unchecked")
    private static void testProcessTextPayloadExtraction() {
        Map<String, Object> extras = new LinkedHashMap<>();
        extras.put(PanelOptionsHelper.EXTRA_PROCESS_TEXT, "Selected query text");

        PanelOptionsHelper.ExtractedPayload payload = PanelOptionsHelper.extractPayload(
                PanelOptionsHelper.ACTION_PROCESS_TEXT,
                extras
        );

        check("source is processText", "processText".equals(payload.source));
        check("action is ACTION_PROCESS_TEXT", PanelOptionsHelper.ACTION_PROCESS_TEXT.equals(payload.action));
        check("text matches selected text", "Selected query text".equals(payload.text));
        check("subject is null", payload.subject == null);
        check("params is null when omitted", payload.params == null);

        // Verify context map output
        Map<String, Object> contextMap = PanelOptionsHelper.buildContextMap(
                "panel-process-1",
                payload.source,
                true,
                payload.action,
                payload.text,
                payload.subject,
                payload.params
        );
        Map<String, Object> panelObj = (Map<String, Object>) contextMap.get(PanelOptionsHelper.NSH_PANEL_KEY);
        check("panelObj source is processText", "processText".equals(panelObj.get("source")));
        check("panelObj text matches", "Selected query text".equals(panelObj.get("text")));
        check("panelObj action matches", PanelOptionsHelper.ACTION_PROCESS_TEXT.equals(panelObj.get("action")));

        // Verify JSON representation
        String json = PanelOptionsHelper.toJson(contextMap);
        check("json contains processText", json.contains("\"source\":\"processText\""));
        check("json contains text payload", json.contains("\"text\":\"Selected query text\""));
    }

    @SuppressWarnings("unchecked")
    private static void testSendPayloadExtraction() {
        Map<String, Object> extras = new LinkedHashMap<>();
        extras.put(PanelOptionsHelper.EXTRA_TEXT, "Shared article link: https://nsh.dev");
        extras.put(PanelOptionsHelper.EXTRA_SUBJECT, "Interesting read");

        PanelOptionsHelper.ExtractedPayload payload = PanelOptionsHelper.extractPayload(
                PanelOptionsHelper.ACTION_SEND,
                extras
        );

        check("source is share", "share".equals(payload.source));
        check("action is ACTION_SEND", PanelOptionsHelper.ACTION_SEND.equals(payload.action));
        check("text matches shared text", "Shared article link: https://nsh.dev".equals(payload.text));
        check("subject matches shared subject", "Interesting read".equals(payload.subject));

        // Verify context serialization
        String json = PanelOptionsHelper.buildContextJson(
                "panel-send-1",
                payload.source,
                true,
                payload.action,
                payload.text,
                payload.subject,
                payload.params
        );
        check("contextJson contains share source", json.contains("\"source\":\"share\""));
        check("contextJson contains text", json.contains("\"text\":\"Shared article link: https://nsh.dev\""));
        check("contextJson contains subject", json.contains("\"subject\":\"Interesting read\""));
    }

    private static void testMalformedAndAbsentExtras() {
        // 1. Completely null/empty extras
        PanelOptionsHelper.ExtractedPayload emptyPayload = PanelOptionsHelper.extractPayload(null, (Map<String, Object>) null);
        check("empty payload source is app", "app".equals(emptyPayload.source));
        check("empty payload action is null", emptyPayload.action == null);
        check("empty payload text is null", emptyPayload.text == null);
        check("empty payload subject is null", emptyPayload.subject == null);
        check("empty payload params is null", emptyPayload.params == null);

        // 2. Non-string extra for EXTRA_TEXT (e.g. Integer)
        Map<String, Object> badTextExtras = new LinkedHashMap<>();
        badTextExtras.put(PanelOptionsHelper.EXTRA_TEXT, Integer.valueOf(12345));
        PanelOptionsHelper.ExtractedPayload nonStringText = PanelOptionsHelper.extractPayload(
                PanelOptionsHelper.ACTION_SEND,
                badTextExtras
        );
        check("non-string text safely ignored", nonStringText.text == null);
        check("source still attributed as share", "share".equals(nonStringText.source));

        // 3. Non-string extra for EXTRA_PROCESS_TEXT (e.g. byte[])
        Map<String, Object> badProcessExtras = new LinkedHashMap<>();
        badProcessExtras.put(PanelOptionsHelper.EXTRA_PROCESS_TEXT, new byte[]{1, 2, 3});
        PanelOptionsHelper.ExtractedPayload nonStringProcess = PanelOptionsHelper.extractPayload(
                PanelOptionsHelper.ACTION_PROCESS_TEXT,
                badProcessExtras
        );
        check("byte[] process text safely ignored", nonStringProcess.text == null);

        // 4. Non-string extra for EXTRA_SUBJECT (e.g. Object)
        Map<String, Object> badSubjectExtras = new LinkedHashMap<>();
        badSubjectExtras.put(PanelOptionsHelper.EXTRA_SUBJECT, new Object());
        PanelOptionsHelper.ExtractedPayload nonStringSubject = PanelOptionsHelper.extractPayload(
                PanelOptionsHelper.ACTION_SEND,
                badSubjectExtras
        );
        check("non-string subject safely ignored", nonStringSubject.subject == null);

        // 5. CharSequence (StringBuilder) handled cleanly
        StringBuilder cs = new StringBuilder("char sequence content");
        Map<String, Object> csExtras = new LinkedHashMap<>();
        csExtras.put(PanelOptionsHelper.EXTRA_TEXT, cs);
        PanelOptionsHelper.ExtractedPayload csPayload = PanelOptionsHelper.extractPayload(
                PanelOptionsHelper.ACTION_SEND,
                csExtras
        );
        check("CharSequence converted to String", "char sequence content".equals(csPayload.text));

        // 6. Malformed JSON in EXTRA_PARAMS_JSON does not throw
        Map<String, Object> badJsonExtras = new LinkedHashMap<>();
        badJsonExtras.put(PanelOptionsHelper.EXTRA_PARAMS_JSON, "{invalid json [");
        PanelOptionsHelper.ExtractedPayload malformedJsonPayload = PanelOptionsHelper.extractPayload(
                null,
                badJsonExtras
        );
        check("malformed json does not crash", malformedJsonPayload.params != null);
    }

    private static void testSourceAttributionRules() {
        // ACTION_PROCESS_TEXT -> processText
        check("ACTION_PROCESS_TEXT attributes to processText",
                "processText".equals(PanelOptionsHelper.attributeSource(null, PanelOptionsHelper.ACTION_PROCESS_TEXT)));

        // ACTION_SEND -> share
        check("ACTION_SEND attributes to share",
                "share".equals(PanelOptionsHelper.attributeSource(null, PanelOptionsHelper.ACTION_SEND)));

        // ACTION_MAIN -> app
        check("ACTION_MAIN attributes to app",
                "app".equals(PanelOptionsHelper.attributeSource(null, PanelOptionsHelper.ACTION_MAIN)));

        // null action -> app
        check("null action attributes to app",
                "app".equals(PanelOptionsHelper.attributeSource(null, null)));

        // ACTION_VIEW -> external
        check("ACTION_VIEW attributes to external",
                "external".equals(PanelOptionsHelper.attributeSource(null, PanelOptionsHelper.ACTION_VIEW)));

        // Custom external action -> external
        check("custom action attributes to external",
                "external".equals(PanelOptionsHelper.attributeSource(null, "com.example.custom.LAUNCH_PANEL")));

        // Explicit EXTRA_SOURCE takes precedence over action
        check("explicit source notification respected",
                "notification".equals(PanelOptionsHelper.attributeSource("notification", PanelOptionsHelper.ACTION_SEND)));
        check("explicit source tile respected",
                "tile".equals(PanelOptionsHelper.attributeSource("tile", PanelOptionsHelper.ACTION_MAIN)));
        check("explicit source alias respected",
                "alias".equals(PanelOptionsHelper.attributeSource("alias", PanelOptionsHelper.ACTION_PROCESS_TEXT)));
        check("explicit custom source respected",
                "custom-trigger".equals(PanelOptionsHelper.attributeSource("custom-trigger", null)));
    }

    private static void testRelaunchPayloadIsolation() {
        // First launch: PROCESS_TEXT with explicit params
        Map<String, Object> firstExtras = new LinkedHashMap<>();
        firstExtras.put(PanelOptionsHelper.EXTRA_PROCESS_TEXT, "Initial selected text");
        firstExtras.put(PanelOptionsHelper.EXTRA_PARAMS_JSON, "{\"initialKey\":\"value1\"}");

        PanelOptionsHelper.ExtractedPayload first = PanelOptionsHelper.extractPayload(
                PanelOptionsHelper.ACTION_PROCESS_TEXT,
                firstExtras
        );
        check("first source is processText", "processText".equals(first.source));
        check("first text matches", "Initial selected text".equals(first.text));
        check("first params matches", first.params instanceof Map);

        // Re-launch: external ACTION_SEND with new text and NO params
        Map<String, Object> secondExtras = new LinkedHashMap<>();
        secondExtras.put(PanelOptionsHelper.EXTRA_TEXT, "New shared text payload");
        secondExtras.put(PanelOptionsHelper.EXTRA_SUBJECT, "Shared Subject");

        PanelOptionsHelper.ExtractedPayload second = PanelOptionsHelper.extractPayload(
                PanelOptionsHelper.ACTION_SEND,
                secondExtras
        );
        check("second source is share", "share".equals(second.source));
        check("second action is ACTION_SEND", PanelOptionsHelper.ACTION_SEND.equals(second.action));
        check("second text is newly extracted", "New shared text payload".equals(second.text));
        check("second subject is newly extracted", "Shared Subject".equals(second.subject));
        // Verify NO LEAKAGE of prior extras:
        check("second params is null and not leaked from first", second.params == null);

        // Third launch: plain internal launch (no extras, ACTION_MAIN)
        PanelOptionsHelper.ExtractedPayload third = PanelOptionsHelper.extractPayload(
                PanelOptionsHelper.ACTION_MAIN,
                Collections.emptyMap()
        );
        check("third source is app", "app".equals(third.source));
        check("third action is ACTION_MAIN", PanelOptionsHelper.ACTION_MAIN.equals(third.action));
        check("third text is null and not leaked", third.text == null);
        check("third subject is null and not leaked", third.subject == null);
        check("third params is null and not leaked", third.params == null);
    }
}
