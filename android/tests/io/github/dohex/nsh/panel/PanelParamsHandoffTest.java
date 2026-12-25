package io.github.dohex.nsh.panel;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Pure JDK unit tests verifying single-instance onNewIntent parameter parsing,
 * runtime intent update handling, and main app handoff channel queue logic.
 */
public final class PanelParamsHandoffTest {

    private static void check(String description, boolean condition) {
        if (!condition) {
            throw new AssertionError("assertion failed: " + description);
        }
    }

    public static void main(String[] args) {
        testOnNewIntentParamParsing();
        testExternalIntentPayloadExtraction();
        testIntentOptionsUpdate();
        testHandoffQueueColdBufferingAndDrain();
        testHandoffQueueWarmDispatch();
        testHandoffQueueStopDisposal();
        testHandoffQueueNoDuplicateDeliveryToSecondListener();
        System.out.println("PanelParamsHandoffTest: all checks passed.");
    }

    @SuppressWarnings("unchecked")
    private static void testOnNewIntentParamParsing() {
        // 1. Valid options JSON with nested params object
        String optionsJson = "{\"params\":{\"tab\":\"dashboard\",\"count\":42},\"dimAmount\":0.6}";
        PanelOptionsHelper.Options options = PanelOptionsHelper.parseOptions(optionsJson);
        check("params object is parsed", options.params instanceof Map);
        Map<String, Object> paramsMap = (Map<String, Object>) options.params;
        check("tab matches", "dashboard".equals(paramsMap.get("tab")));
        check("count matches", Integer.valueOf(42).equals(paramsMap.get("count")));

        String extractedJson = PanelOptionsHelper.extractParamsJson(optionsJson, null, null, null, null);
        check("extracted params JSON contains tab", extractedJson.contains("\"tab\":\"dashboard\""));
        check("extracted params JSON contains count", extractedJson.contains("\"count\":42"));

        // 2. Options JSON without params
        String emptyOptions = "{\"blur\":true}";
        String extractedEmpty = PanelOptionsHelper.extractParamsJson(emptyOptions, null, null, null, null);
        check("extracted empty params is null string", "null".equals(extractedEmpty));

        // 3. Direct params JSON priority
        String directJson = "{\"directKey\":\"directVal\"}";
        String extractedDirect = PanelOptionsHelper.extractParamsJson(optionsJson, directJson, null, null, null);
        check("direct params JSON is preserved", extractedDirect.contains("\"directKey\":\"directVal\""));
    }

    @SuppressWarnings("unchecked")
    private static void testExternalIntentPayloadExtraction() {
        // When no caller optionsJson or paramsJson is present, but an external ACTION_SEND or ACTION_PROCESS_TEXT arrives
        String extractedExternal = PanelOptionsHelper.extractParamsJson(
                null,
                null,
                "android.intent.action.SEND",
                "Shared markdown notes",
                "Meeting summary"
        );

        check("external payload extracted", extractedExternal != null && !"null".equals(extractedExternal));
        Object parsed = PanelOptionsHelper.parseJson(extractedExternal);
        check("parsed is a map", parsed instanceof Map);
        Map<String, Object> map = (Map<String, Object>) parsed;
        check("action matches", "android.intent.action.SEND".equals(map.get("action")));
        check("text matches", "Shared markdown notes".equals(map.get("text")));
        check("subject matches", "Meeting summary".equals(map.get("subject")));
    }

    private static void testIntentOptionsUpdate() {
        // Initial launch options
        String initialJson = "{\"dimAmount\":0.2,\"params\":{\"session\":1},\"softInputMode\":\"adjustResize\"}";
        PanelOptionsHelper.Options initial = PanelOptionsHelper.parseOptions(initialJson);
        check("initial dimAmount is 0.2", Math.abs(initial.dimAmount - 0.2f) < 0.001f);
        check("initial softInputMode is adjustResize", "adjustResize".equals(initial.softInputMode));

        // Re-launch onNewIntent options update (e.g. updating params and dim amount)
        String updateJson = "{\"dimAmount\":0.7,\"params\":{\"session\":2}}";
        PanelOptionsHelper.Options updated = PanelOptionsHelper.updateOptions(initial, updateJson);
        check("updated dimAmount is 0.7", Math.abs(updated.dimAmount - 0.7f) < 0.001f);
        check("updated softInputMode preserved adjustResize", "adjustResize".equals(updated.softInputMode));

        Object parsedParams = updated.params;
        check("updated params is a map", parsedParams instanceof Map);
        check("updated session is 2", Integer.valueOf(2).equals(((Map<?, ?>) parsedParams).get("session")));
    }

    private static void testHandoffQueueColdBufferingAndDrain() {
        PanelHandoffQueue queue = new PanelHandoffQueue();
        check("new queue is empty", queue.size() == 0);
        check("has no listeners", !queue.hasListeners());

        // Cold start: openMainApp called multiple times before main app registers listener
        queue.enqueue("{\"route\":\"/inbox\",\"id\":101}");
        queue.enqueue("{\"route\":\"/compose\",\"draft\":true}");
        check("queue holds 2 items", queue.size() == 2);

        // Main app registers listener after cold start
        List<String> delivered = new ArrayList<>();
        Runnable stop = queue.registerListener(delivered::add);

        check("queue drained immediately to new listener", queue.size() == 0);
        check("delivered 2 items", delivered.size() == 2);
        check("first item in order", delivered.get(0).contains("\"id\":101"));
        check("second item in order", delivered.get(1).contains("\"draft\":true"));

        stop.run();
        check("has no listeners after stop", !queue.hasListeners());
    }

    private static void testHandoffQueueWarmDispatch() {
        PanelHandoffQueue queue = new PanelHandoffQueue();
        List<String> delivered = new ArrayList<>();
        Runnable stop = queue.registerListener(delivered::add);
        check("has listeners", queue.hasListeners());

        // Warm dispatch: immediately delivers without queueing
        queue.enqueue("{\"event\":\"refresh\"}");
        check("queue remains 0 during warm dispatch", queue.size() == 0);
        check("delivered size is 1", delivered.size() == 1);
        check("delivered event matches", delivered.get(0).contains("\"event\":\"refresh\""));

        stop.run();
    }

    private static void testHandoffQueueStopDisposal() {
        PanelHandoffQueue queue = new PanelHandoffQueue();
        List<String> delivered = new ArrayList<>();
        Runnable stop = queue.registerListener(delivered::add);

        queue.enqueue("{\"item\":1}");
        check("item 1 delivered", delivered.size() == 1);

        // Dispose listener handle
        stop.run();
        check("no listeners registered", !queue.hasListeners());

        // Subsequent enqueue should be buffered since no listeners remain
        queue.enqueue("{\"item\":2}");
        check("item 2 was not delivered to stopped listener", delivered.size() == 1);
        check("item 2 is queued", queue.size() == 1);
    }

    private static void testHandoffQueueNoDuplicateDeliveryToSecondListener() {
        PanelHandoffQueue queue = new PanelHandoffQueue();
        queue.enqueue("{\"token\":\"once\"}");

        List<String> firstListener = new ArrayList<>();
        Runnable stop1 = queue.registerListener(firstListener::add);
        check("first listener received token", firstListener.size() == 1);
        check("queue drained", queue.size() == 0);

        // A second listener registered later should NOT receive the already-drained token
        List<String> secondListener = new ArrayList<>();
        Runnable stop2 = queue.registerListener(secondListener::add);
        check("second listener does not receive already-drained item", secondListener.isEmpty());

        // Future enqueue delivers to both active listeners
        queue.enqueue("{\"token\":\"broadcast\"}");
        check("first listener got broadcast", firstListener.size() == 2);
        check("second listener got broadcast", secondListener.size() == 1);

        stop1.run();
        stop2.run();
    }
}
