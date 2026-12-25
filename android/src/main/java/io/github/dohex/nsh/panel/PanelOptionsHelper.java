package io.github.dohex.nsh.panel;

import java.lang.reflect.Array;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Pure JDK helper for parsing, normalizing, and serializing PanelOptions
 * and namespaced PanelContext without Android platform dependencies.
 */
public final class PanelOptionsHelper {

    /** Reserved host parameter namespace key for panel metadata. */
    public static final String NSH_PANEL_KEY = "nshPanel";

    /** Intent extra key carrying the unique allocated panel session ID. */
    public static final String EXTRA_PANEL_ID = "io.github.dohex.nsh.panel.PANEL_ID";

    /** Intent extra key carrying the options JSON string payload. */
    public static final String EXTRA_OPTIONS_JSON = "io.github.dohex.nsh.panel.OPTIONS_JSON";

    /** Intent extra key carrying the caller-supplied params JSON payload directly. */
    public static final String EXTRA_PARAMS_JSON = "io.github.dohex.nsh.panel.PARAMS_JSON";

    /** Intent extra key carrying the development server WebSocket URL override. */
    public static final String EXTRA_DEV_SERVER_URL = "io.github.dohex.nsh.panel.DEV_SERVER_URL";

    /** Intent extra key carrying the entry origin source identifier. */
    public static final String EXTRA_SOURCE = "io.github.dohex.nsh.panel.SOURCE";

    /** Android platform action for processing selected text. */
    public static final String ACTION_PROCESS_TEXT = "android.intent.action.PROCESS_TEXT";

    /** Android platform action for sharing content. */
    public static final String ACTION_SEND = "android.intent.action.SEND";

    /** Android platform action for viewing data. */
    public static final String ACTION_VIEW = "android.intent.action.VIEW";

    /** Android platform standard main launch action. */
    public static final String ACTION_MAIN = "android.intent.action.MAIN";

    /** Android platform extra key for processed text payload. */
    public static final String EXTRA_PROCESS_TEXT = "android.intent.extra.PROCESS_TEXT";

    /** Android platform extra key for shared text payload. */
    public static final String EXTRA_TEXT = "android.intent.extra.TEXT";

    /** Android platform extra key for shared subject payload. */
    public static final String EXTRA_SUBJECT = "android.intent.extra.SUBJECT";

    private PanelOptionsHelper() {}

    /**
     * Normalized options configuring a panel session window.
     */
    public static final class Options {
        public Object params = null;
        public boolean blur = true;
        public float blurRadiusDp = 32.0f;
        public int blurInMs = 300;
        public int blurOutMs = 200;
        public float dimAmount = 0.0f;
        public String statusBarAppearance = "auto";
        public String navigationBarAppearance = "auto";
        public String softInputMode = "adjustResize";
        public boolean showWhenLocked = false;
        public boolean closeOnStop = false;
        public boolean systemTransition = false;
        public String devServerUrl = null;
    }

    /**
     * Clamps dim amount between 0.0 and 1.0 inclusive.
     */
    public static float clampDimAmount(float value) {
        if (Float.isNaN(value) || value < 0.0f) {
            return 0.0f;
        }
        if (value > 1.0f) {
            return 1.0f;
        }
        return value;
    }

    /**
     * Clamps blur radius in DP to >= 0.0f.
     */
    public static float clampBlurRadius(float dp) {
        if (Float.isNaN(dp) || dp < 0.0f) {
            return 0.0f;
        }
        return dp;
    }

    /**
     * Clamps duration in milliseconds to >= 0.
     */
    public static int clampDuration(int durationMs) {
        return Math.max(0, durationMs);
    }

    /**
     * Converts DP (density-independent pixels) to physical screen pixels based on display density.
     */
    public static int dpToPx(float dp, float density) {
        if (Float.isNaN(dp) || dp <= 0.0f || Float.isNaN(density) || density <= 0.0f) {
            return 0;
        }
        return Math.max(0, Math.round(dp * density));
    }

    /**
     * Converts physical screen pixels to DP based on display density.
     */
    public static float pxToDp(int px, float density) {
        if (px <= 0 || Float.isNaN(density) || density <= 0.0f) {
            return 0.0f;
        }
        return px / density;
    }

    /**
     * Interpolates blur radius between fromPx and toPx given a normalized animation fraction (0.0..1.0).
     */
    public static int interpolateBlurRadius(int fromPx, int toPx, float fraction) {
        if (Float.isNaN(fraction) || fraction <= 0.0f) {
            return fromPx;
        }
        if (fraction >= 1.0f) {
            return toPx;
        }
        return Math.round(fromPx + (toPx - fromPx) * fraction);
    }

    /**
     * Calculates the normalized progress fraction (0.0..1.0) of an animation given elapsed and duration ms.
     */
    public static float calculateAnimationFraction(long elapsedMs, long durationMs) {
        if (durationMs <= 0) {
            return 1.0f;
        }
        if (elapsedMs <= 0) {
            return 0.0f;
        }
        if (elapsedMs >= durationMs) {
            return 1.0f;
        }
        return (float) elapsedMs / (float) durationMs;
    }

    /**
     * Normalizes bar appearance string to "auto", "light", or "dark".
     */
    public static String normalizeBarAppearance(String appearance) {
        if (appearance == null) {
            return "auto";
        }
        String lower = appearance.trim().toLowerCase();
        if ("light".equals(lower)) {
            return "light";
        }
        if ("dark".equals(lower)) {
            return "dark";
        }
        return "auto";
    }

    /**
     * Normalizes soft input mode string to "adjustResize", "adjustPan", or "adjustNothing".
     */
    public static String normalizeSoftInputMode(String mode) {
        if (mode == null) {
            return "adjustResize";
        }
        String lower = mode.trim().toLowerCase();
        if ("adjustpan".equals(lower)) {
            return "adjustPan";
        }
        if ("adjustnothing".equals(lower)) {
            return "adjustNothing";
        }
        return "adjustResize";
    }

    /**
     * Parses an options JSON string into an {@link Options} instance with clamped values and defaults.
     */
    @SuppressWarnings("unchecked")
    public static Options parseOptions(String json) {
        Options options = new Options();
        if (json == null || json.trim().isEmpty()) {
            return options;
        }

        Object parsed;
        try {
            parsed = parseJson(json);
        } catch (Exception e) {
            return options;
        }

        if (!(parsed instanceof Map)) {
            return options;
        }

        Map<String, Object> map = (Map<String, Object>) parsed;

        if (map.containsKey("params")) {
            options.params = map.get("params");
        }
        if (map.containsKey("blur") && map.get("blur") instanceof Boolean) {
            options.blur = (Boolean) map.get("blur");
        }
        if (map.containsKey("blurRadiusDp") && map.get("blurRadiusDp") instanceof Number) {
            options.blurRadiusDp = clampBlurRadius(((Number) map.get("blurRadiusDp")).floatValue());
        }
        if (map.containsKey("blurInMs") && map.get("blurInMs") instanceof Number) {
            options.blurInMs = clampDuration(((Number) map.get("blurInMs")).intValue());
        }
        if (map.containsKey("blurOutMs") && map.get("blurOutMs") instanceof Number) {
            options.blurOutMs = clampDuration(((Number) map.get("blurOutMs")).intValue());
        }
        if (map.containsKey("dimAmount") && map.get("dimAmount") instanceof Number) {
            options.dimAmount = clampDimAmount(((Number) map.get("dimAmount")).floatValue());
        }
        if (map.containsKey("statusBarAppearance") && map.get("statusBarAppearance") instanceof String) {
            options.statusBarAppearance = normalizeBarAppearance((String) map.get("statusBarAppearance"));
        }
        if (map.containsKey("navigationBarAppearance") && map.get("navigationBarAppearance") instanceof String) {
            options.navigationBarAppearance = normalizeBarAppearance((String) map.get("navigationBarAppearance"));
        }
        if (map.containsKey("softInputMode") && map.get("softInputMode") instanceof String) {
            options.softInputMode = normalizeSoftInputMode((String) map.get("softInputMode"));
        }
        if (map.containsKey("showWhenLocked") && map.get("showWhenLocked") instanceof Boolean) {
            options.showWhenLocked = (Boolean) map.get("showWhenLocked");
        }
        if (map.containsKey("closeOnStop") && map.get("closeOnStop") instanceof Boolean) {
            options.closeOnStop = (Boolean) map.get("closeOnStop");
        }
        if (map.containsKey("systemTransition") && map.get("systemTransition") instanceof Boolean) {
            options.systemTransition = (Boolean) map.get("systemTransition");
        }
        if (map.containsKey("devServerUrl") && map.get("devServerUrl") instanceof String) {
            options.devServerUrl = (String) map.get("devServerUrl");
        }

        return options;
    }

    /**
     * Updates an existing Options instance with new options parsed from JSON,
     * modifying only the specified properties and preserving existing configurations.
     */
    @SuppressWarnings("unchecked")
    public static Options updateOptions(Options current, String updateJson) {
        if (current == null) {
            return parseOptions(updateJson);
        }
        if (updateJson == null || updateJson.trim().isEmpty()) {
            return current;
        }

        Object parsed;
        try {
            parsed = parseJson(updateJson);
        } catch (Exception e) {
            return current;
        }

        if (!(parsed instanceof Map)) {
            return current;
        }

        Map<String, Object> map = (Map<String, Object>) parsed;

        if (map.containsKey("params")) {
            current.params = map.get("params");
        }
        if (map.containsKey("blur") && map.get("blur") instanceof Boolean) {
            current.blur = (Boolean) map.get("blur");
        }
        if (map.containsKey("blurRadiusDp") && map.get("blurRadiusDp") instanceof Number) {
            current.blurRadiusDp = ((Number) map.get("blurRadiusDp")).floatValue();
        }
        if (map.containsKey("blurInMs") && map.get("blurInMs") instanceof Number) {
            current.blurInMs = ((Number) map.get("blurInMs")).intValue();
        }
        if (map.containsKey("blurOutMs") && map.get("blurOutMs") instanceof Number) {
            current.blurOutMs = ((Number) map.get("blurOutMs")).intValue();
        }
        if (map.containsKey("dimAmount") && map.get("dimAmount") instanceof Number) {
            current.dimAmount = clampDimAmount(((Number) map.get("dimAmount")).floatValue());
        }
        if (map.containsKey("statusBarAppearance") && map.get("statusBarAppearance") instanceof String) {
            current.statusBarAppearance = (String) map.get("statusBarAppearance");
        }
        if (map.containsKey("navigationBarAppearance") && map.get("navigationBarAppearance") instanceof String) {
            current.navigationBarAppearance = (String) map.get("navigationBarAppearance");
        }
        if (map.containsKey("softInputMode") && map.get("softInputMode") instanceof String) {
            current.softInputMode = (String) map.get("softInputMode");
        }
        if (map.containsKey("showWhenLocked") && map.get("showWhenLocked") instanceof Boolean) {
            current.showWhenLocked = (Boolean) map.get("showWhenLocked");
        }
        if (map.containsKey("closeOnStop") && map.get("closeOnStop") instanceof Boolean) {
            current.closeOnStop = (Boolean) map.get("closeOnStop");
        }
        if (map.containsKey("systemTransition") && map.get("systemTransition") instanceof Boolean) {
            current.systemTransition = (Boolean) map.get("systemTransition");
        }
        if (map.containsKey("devServerUrl") && map.get("devServerUrl") instanceof String) {
            current.devServerUrl = (String) map.get("devServerUrl");
        }

        return current;
    }

    /**
     * Extracts or derives caller parameters as a JSON string suitable for JNI dispatch.
     * Prioritizes directParamsJson, then optionsJson nested params, then external intent payloads.
     */
    public static String extractParamsJson(
            String optionsJson,
            String directParamsJson,
            String action,
            String text,
            String subject
    ) {
        if (directParamsJson != null && !directParamsJson.trim().isEmpty()) {
            return directParamsJson.trim();
        }

        if (optionsJson != null && !optionsJson.trim().isEmpty()) {
            Options options = parseOptions(optionsJson);
            if (options.params != null) {
                return toJson(options.params);
            }
        }

        if (text != null || subject != null || (action != null && !"android.intent.action.MAIN".equals(action))) {
            Map<String, Object> externalPayload = new LinkedHashMap<>();
            if (action != null) externalPayload.put("action", action);
            if (text != null) externalPayload.put("text", text);
            if (subject != null) externalPayload.put("subject", subject);
            return toJson(externalPayload);
        }

        return "null";
    }

    /**
     * Builds a namespaced context Map suitable for passing directly to {@code NshView.setParams}.
     */
    public static Map<String, Object> buildContextMap(
            String panelId,
            String source,
            boolean blurEnabled,
            String action,
            String text,
            String subject,
            Object params
    ) {
        Map<String, Object> panelContext = new LinkedHashMap<>();
        panelContext.put("id", panelId);
        panelContext.put("source", source != null ? source : "app");
        panelContext.put("blurEnabled", blurEnabled);
        if (action != null) panelContext.put("action", action);
        if (text != null) panelContext.put("text", text);
        if (subject != null) panelContext.put("subject", subject);
        if (params != null) panelContext.put("params", params);

        Map<String, Object> root = new LinkedHashMap<>();
        root.put(NSH_PANEL_KEY, panelContext);
        return root;
    }

    /**
     * Builds a namespaced context JSON string suitable for JNI dispatch.
     */
    public static String buildContextJson(
            String panelId,
            String source,
            boolean blurEnabled,
            String action,
            String text,
            String subject,
            Object params
    ) {
        Map<String, Object> map = buildContextMap(panelId, source, blurEnabled, action, text, subject, params);
        return toJson(map);
    }

    /**
     * Provider interface abstracting extra lookup for pure JDK extraction.
     */
    public interface ExtraProvider {
        Object getExtra(String key);
        boolean hasExtra(String key);
    }

    /**
     * Payload extracted safely from an external or contract Intent.
     */
    public static final class ExtractedPayload {
        public final String source;
        public final String action;
        public final String text;
        public final String subject;
        public final Object params;

        public ExtractedPayload(String source, String action, String text, String subject, Object params) {
            this.source = source != null ? source : "app";
            this.action = action;
            this.text = text;
            this.subject = subject;
            this.params = params;
        }
    }

    /**
     * Lightweight pure-JDK representation of a launch contract Intent.
     */
    public static final class ContractIntent implements ExtraProvider {
        private String action;
        private final Map<String, Object> extras = new LinkedHashMap<>();

        public ContractIntent() {}

        public ContractIntent(String action) {
            this.action = action;
        }

        public String getAction() {
            return action;
        }

        public ContractIntent setAction(String action) {
            this.action = action;
            return this;
        }

        public ContractIntent putExtra(String key, Object value) {
            if (value != null) {
                extras.put(key, value);
            } else {
                extras.remove(key);
            }
            return this;
        }

        @Override
        public Object getExtra(String key) {
            return extras.get(key);
        }

        @Override
        public boolean hasExtra(String key) {
            return extras.containsKey(key);
        }

        public Map<String, Object> getExtras() {
            return Collections.unmodifiableMap(extras);
        }
    }

    /**
     * Builds a contract Intent with options JSON only.
     */
    public static ContractIntent buildContractIntent(String optionsJson) {
        return buildContractIntent(null, null, optionsJson);
    }

    /**
     * Builds a contract Intent with params JSON and options JSON.
     */
    public static ContractIntent buildContractIntent(String paramsJson, String optionsJson) {
        return buildContractIntent(null, paramsJson, optionsJson);
    }

    /**
     * Builds a contract Intent with source, params JSON, and options JSON.
     */
    public static ContractIntent buildContractIntent(String source, String paramsJson, String optionsJson) {
        ContractIntent intent = new ContractIntent();
        if (source != null) {
            intent.putExtra(EXTRA_SOURCE, source);
        }
        if (paramsJson != null) {
            intent.putExtra(EXTRA_PARAMS_JSON, paramsJson);
        }
        if (optionsJson != null) {
            intent.putExtra(EXTRA_OPTIONS_JSON, optionsJson);
        }
        return intent;
    }

    /**
     * Safely converts an extra value to String if it is a CharSequence or Character.
     * Returns null for non-string / non-CharSequence objects without throwing.
     */
    public static String safeExtractString(Object value) {
        if (value == null) {
            return null;
        }
        if (value instanceof CharSequence || value instanceof Character) {
            return value.toString();
        }
        return null;
    }

    /**
     * Attributes the panel entry point source based on explicit EXTRA_SOURCE and Intent action.
     */
    public static String attributeSource(String explicitSource, String action) {
        if (explicitSource != null && !explicitSource.trim().isEmpty()) {
            return explicitSource.trim();
        }
        if (ACTION_PROCESS_TEXT.equals(action)) {
            return "processText";
        }
        if (ACTION_SEND.equals(action)) {
            return "share";
        }
        if (action != null && !ACTION_MAIN.equals(action)) {
            return "external";
        }
        return "app";
    }

    /**
     * Creates an {@link ExtraProvider} backed by a Map.
     */
    public static ExtraProvider fromMap(final Map<String, ?> map) {
        if (map == null) {
            return new ExtraProvider() {
                @Override public Object getExtra(String key) { return null; }
                @Override public boolean hasExtra(String key) { return false; }
            };
        }
        return new ExtraProvider() {
            @Override public Object getExtra(String key) { return map.get(key); }
            @Override public boolean hasExtra(String key) { return map.containsKey(key); }
        };
    }

    /**
     * Safely extracts the Intent payload without crashing on missing or non-string extras.
     */
    public static ExtractedPayload extractPayload(String action, Map<String, ?> extras) {
        return extractPayload(action, fromMap(extras), null);
    }

    /**
     * Safely extracts the Intent payload with default caller options parameters.
     */
    public static ExtractedPayload extractPayload(String action, Map<String, ?> extras, Object optionsParams) {
        return extractPayload(action, fromMap(extras), optionsParams);
    }

    /**
     * Safely extracts the Intent payload from an {@link ExtraProvider}.
     */
    public static ExtractedPayload extractPayload(String action, ExtraProvider extras, Object optionsParams) {
        if (extras == null) {
            extras = fromMap(null);
        }

        String explicitSource = safeExtractString(extras.getExtra(EXTRA_SOURCE));
        String source = attributeSource(explicitSource, action);

        String text = null;
        if (extras.hasExtra(EXTRA_PROCESS_TEXT)) {
            text = safeExtractString(extras.getExtra(EXTRA_PROCESS_TEXT));
        }
        if (text == null && extras.hasExtra(EXTRA_TEXT)) {
            text = safeExtractString(extras.getExtra(EXTRA_TEXT));
        }

        String subject = null;
        if (extras.hasExtra(EXTRA_SUBJECT)) {
            subject = safeExtractString(extras.getExtra(EXTRA_SUBJECT));
        }

        Object params = optionsParams;
        if (extras.hasExtra(EXTRA_PARAMS_JSON)) {
            String paramsJson = safeExtractString(extras.getExtra(EXTRA_PARAMS_JSON));
            if (paramsJson != null && !paramsJson.trim().isEmpty()) {
                try {
                    params = parseJson(paramsJson);
                } catch (Exception ignored) {
                    params = paramsJson;
                }
            }
        }

        return new ExtractedPayload(source, action, text, subject, params);
    }

    /**
     * Serializes an arbitrary Java object (Maps, Lists, Strings, Numbers, Booleans) to JSON.
     */
    public static String toJson(Object value) {
        StringBuilder out = new StringBuilder();
        writeJson(out, value);
        return out.toString();
    }

    private static void writeJson(StringBuilder out, Object value) {
        if (value == null) {
            out.append("null");
        } else if (value instanceof Boolean) {
            out.append(value);
        } else if (value instanceof Number) {
            double d = ((Number) value).doubleValue();
            if (Double.isNaN(d) || Double.isInfinite(d)) {
                out.append("null");
            } else if (value instanceof Integer || value instanceof Long || value instanceof Short || value instanceof Byte) {
                out.append(((Number) value).longValue());
            } else {
                out.append(value);
            }
        } else if (value instanceof CharSequence || value instanceof Character) {
            writeJsonString(out, value.toString());
        } else if (value instanceof Map) {
            out.append('{');
            boolean first = true;
            for (Map.Entry<?, ?> entry : ((Map<?, ?>) value).entrySet()) {
                if (!(entry.getKey() instanceof String)) continue;
                if (!first) out.append(',');
                first = false;
                writeJsonString(out, (String) entry.getKey());
                out.append(':');
                writeJson(out, entry.getValue());
            }
            out.append('}');
        } else if (value instanceof Iterable) {
            out.append('[');
            boolean first = true;
            for (Object item : (Iterable<?>) value) {
                if (!first) out.append(',');
                first = false;
                writeJson(out, item);
            }
            out.append(']');
        } else if (value.getClass().isArray() && !(value instanceof byte[])) {
            out.append('[');
            for (int i = 0, n = Array.getLength(value); i < n; i++) {
                if (i > 0) out.append(',');
                writeJson(out, Array.get(value, i));
            }
            out.append(']');
        } else {
            out.append("null");
        }
    }

    private static void writeJsonString(StringBuilder out, String s) {
        out.append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"': out.append("\\\""); break;
                case '\\': out.append("\\\\"); break;
                case '\n': out.append("\\n"); break;
                case '\r': out.append("\\r"); break;
                case '\t': out.append("\\t"); break;
                case '\b': out.append("\\b"); break;
                case '\f': out.append("\\f"); break;
                default:
                    if (c < 0x20) {
                        out.append(String.format("\\u%04x", (int) c));
                    } else {
                        out.append(c);
                    }
            }
        }
        out.append('"');
    }

    /**
     * Parses a JSON string into nested Java Maps, Lists, Strings, Booleans, Numbers, or null.
     */
    public static Object parseJson(String text) {
        if (text == null) return null;
        JsonParser parser = new JsonParser(text.trim());
        return parser.parse();
    }

    private static final class JsonParser {
        private final String src;
        private int idx = 0;

        JsonParser(String src) {
            this.src = src;
        }

        Object parse() {
            skipWhitespace();
            if (idx >= src.length()) return null;
            Object val = parseValue();
            skipWhitespace();
            return val;
        }

        private void skipWhitespace() {
            while (idx < src.length()) {
                char c = src.charAt(idx);
                if (c == ' ' || c == '\t' || c == '\n' || c == '\r') {
                    idx++;
                } else {
                    break;
                }
            }
        }

        private Object parseValue() {
            skipWhitespace();
            if (idx >= src.length()) return null;
            char c = src.charAt(idx);
            if (c == '{') return parseObject();
            if (c == '[') return parseArray();
            if (c == '"') return parseString();
            if (c == 't' || c == 'f') return parseBoolean();
            if (c == 'n') return parseNull();
            if (c == '-' || (c >= '0' && c <= '9')) return parseNumber();
            throw new IllegalArgumentException("Unexpected character at " + idx + ": " + c);
        }

        private Map<String, Object> parseObject() {
            idx++; // skip '{'
            Map<String, Object> map = new LinkedHashMap<>();
            skipWhitespace();
            if (idx < src.length() && src.charAt(idx) == '}') {
                idx++;
                return map;
            }
            while (idx < src.length()) {
                skipWhitespace();
                String key = parseString();
                skipWhitespace();
                if (idx >= src.length() || src.charAt(idx) != ':') {
                    throw new IllegalArgumentException("Expected ':' at " + idx);
                }
                idx++; // skip ':'
                Object value = parseValue();
                map.put(key, value);
                skipWhitespace();
                if (idx < src.length() && src.charAt(idx) == ',') {
                    idx++;
                } else if (idx < src.length() && src.charAt(idx) == '}') {
                    idx++;
                    break;
                } else {
                    throw new IllegalArgumentException("Expected ',' or '}' at " + idx);
                }
            }
            return map;
        }

        private List<Object> parseArray() {
            idx++; // skip '['
            List<Object> list = new ArrayList<>();
            skipWhitespace();
            if (idx < src.length() && src.charAt(idx) == ']') {
                idx++;
                return list;
            }
            while (idx < src.length()) {
                Object value = parseValue();
                list.add(value);
                skipWhitespace();
                if (idx < src.length() && src.charAt(idx) == ',') {
                    idx++;
                } else if (idx < src.length() && src.charAt(idx) == ']') {
                    idx++;
                    break;
                } else {
                    throw new IllegalArgumentException("Expected ',' or ']' at " + idx);
                }
            }
            return list;
        }

        private String parseString() {
            if (src.charAt(idx) != '"') {
                throw new IllegalArgumentException("Expected '\"' at " + idx);
            }
            idx++; // skip opening '"'
            StringBuilder sb = new StringBuilder();
            while (idx < src.length()) {
                char c = src.charAt(idx++);
                if (c == '"') {
                    return sb.toString();
                } else if (c == '\\') {
                    if (idx >= src.length()) break;
                    char esc = src.charAt(idx++);
                    switch (esc) {
                        case '"': sb.append('"'); break;
                        case '\\': sb.append('\\'); break;
                        case '/': sb.append('/'); break;
                        case 'b': sb.append('\b'); break;
                        case 'f': sb.append('\f'); break;
                        case 'n': sb.append('\n'); break;
                        case 'r': sb.append('\r'); break;
                        case 't': sb.append('\t'); break;
                        case 'u':
                            if (idx + 4 <= src.length()) {
                                String hex = src.substring(idx, idx + 4);
                                idx += 4;
                                sb.append((char) Integer.parseInt(hex, 16));
                            }
                            break;
                        default:
                            sb.append(esc);
                            break;
                    }
                } else {
                    sb.append(c);
                }
            }
            return sb.toString();
        }

        private Boolean parseBoolean() {
            if (src.startsWith("true", idx)) {
                idx += 4;
                return Boolean.TRUE;
            }
            if (src.startsWith("false", idx)) {
                idx += 5;
                return Boolean.FALSE;
            }
            throw new IllegalArgumentException("Invalid boolean at " + idx);
        }

        private Object parseNull() {
            if (src.startsWith("null", idx)) {
                idx += 4;
                return null;
            }
            throw new IllegalArgumentException("Invalid null at " + idx);
        }

        private Number parseNumber() {
            int start = idx;
            if (src.charAt(idx) == '-') idx++;
            while (idx < src.length() && src.charAt(idx) >= '0' && src.charAt(idx) <= '9') {
                idx++;
            }
            boolean isFloat = false;
            if (idx < src.length() && src.charAt(idx) == '.') {
                isFloat = true;
                idx++;
                while (idx < src.length() && src.charAt(idx) >= '0' && src.charAt(idx) <= '9') {
                    idx++;
                }
            }
            if (idx < src.length() && (src.charAt(idx) == 'e' || src.charAt(idx) == 'E')) {
                isFloat = true;
                idx++;
                if (idx < src.length() && (src.charAt(idx) == '+' || src.charAt(idx) == '-')) {
                    idx++;
                }
                while (idx < src.length() && src.charAt(idx) >= '0' && src.charAt(idx) <= '9') {
                    idx++;
                }
            }
            String numStr = src.substring(start, idx);
            if (isFloat) {
                return Double.parseDouble(numStr);
            } else {
                long val = Long.parseLong(numStr);
                if (val >= Integer.MIN_VALUE && val <= Integer.MAX_VALUE) {
                    return (int) val;
                }
                return val;
            }
        }
    }
}
