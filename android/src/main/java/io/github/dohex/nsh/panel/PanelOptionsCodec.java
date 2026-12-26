package io.github.dohex.nsh.panel;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Pure-JDK encoder/decoder for Panel launch options, reserved {@code nshPanel} context payloads,
 * mode detection, and RFC-8259 JSON serialization.
 */
final class PanelOptionsCodec {
    static final String EXTRA_SOURCE = "io.github.dohex.nsh.panel.extra.SOURCE";
    static final String EXTRA_PARAMS_JSON = "io.github.dohex.nsh.panel.extra.PARAMS_JSON";
    static final String EXTRA_OPTIONS_JSON = "io.github.dohex.nsh.panel.extra.OPTIONS_JSON";

    static final String ACTION_PROCESS_TEXT = "android.intent.action.PROCESS_TEXT";
    static final String ACTION_SEND = "android.intent.action.SEND";

    static final String DEFAULT_SOURCE = "inApp";
    static final String SOURCE_EXTERNAL = "external";
    static final String SOURCE_PROCESS_TEXT = "processText";
    static final String SOURCE_SHARE = "share";
    static final String DEFAULT_DEV_SERVER_URL = "ws://127.0.0.1:8790/ws";
    static final String PANEL_NAMESPACE_KEY = "nshPanel";
    static final String HOST_EVENT_PANEL_CONTEXT = "nshPanel:context";

    static final boolean DEFAULT_BLUR = true;
    static final float DEFAULT_BLUR_RADIUS_DP = 32.0f;
    static final int DEFAULT_BLUR_IN_MS = 300;
    static final int DEFAULT_BLUR_OUT_MS = 200;
    static final float DEFAULT_DIM_AMOUNT = 0.0f;
    static final String DEFAULT_BAR_APPEARANCE = "auto";
    static final String SOFT_INPUT_ADJUST_RESIZE = "adjustResize";
    static final String SOFT_INPUT_ADJUST_PAN = "adjustPan";
    static final String SOFT_INPUT_ADJUST_NOTHING = "adjustNothing";
    static final String DEFAULT_SOFT_INPUT_MODE = SOFT_INPUT_ADJUST_RESIZE;
    static final boolean DEFAULT_SHOW_WHEN_LOCKED = false;
    static final boolean DEFAULT_CLOSE_ON_STOP = false;
    static final boolean DEFAULT_SYSTEM_TRANSITION = false;

    private PanelOptionsCodec() {}

    enum LaunchMode {
        RUST_APP,
        ASSET_BUNDLE,
        DEV_SERVER
    }

    static final class Options {
        final boolean blur;
        final float blurRadiusDp;
        final int blurInMs;
        final int blurOutMs;
        final float dimAmount;
        final String statusBarAppearance;
        final String navigationBarAppearance;
        final String softInputMode;
        final boolean showWhenLocked;
        final boolean closeOnStop;
        final boolean systemTransition;
        final String devServerUrl;

        Options(
                boolean blur,
                float blurRadiusDp,
                int blurInMs,
                int blurOutMs,
                float dimAmount,
                String statusBarAppearance,
                String navigationBarAppearance,
                String softInputMode,
                boolean showWhenLocked,
                boolean closeOnStop,
                boolean systemTransition,
                String devServerUrl) {
            this.blur = blur;
            this.blurRadiusDp = clampNonNegative(blurRadiusDp);
            this.blurInMs = Math.max(0, blurInMs);
            this.blurOutMs = Math.max(0, blurOutMs);
            this.dimAmount = clampUnit(dimAmount);
            this.statusBarAppearance = nonBlankOrDefault(statusBarAppearance, DEFAULT_BAR_APPEARANCE);
            this.navigationBarAppearance = nonBlankOrDefault(navigationBarAppearance, DEFAULT_BAR_APPEARANCE);
            this.softInputMode = normalizeSoftInputMode(softInputMode);
            this.showWhenLocked = showWhenLocked;
            this.closeOnStop = closeOnStop;
            this.systemTransition = systemTransition;
            this.devServerUrl = nonBlankOrNull(devServerUrl);
        }

        static Options defaults() {
            return new Options(
                    DEFAULT_BLUR,
                    DEFAULT_BLUR_RADIUS_DP,
                    DEFAULT_BLUR_IN_MS,
                    DEFAULT_BLUR_OUT_MS,
                    DEFAULT_DIM_AMOUNT,
                    DEFAULT_BAR_APPEARANCE,
                    DEFAULT_BAR_APPEARANCE,
                    DEFAULT_SOFT_INPUT_MODE,
                    DEFAULT_SHOW_WHEN_LOCKED,
                    DEFAULT_CLOSE_ON_STOP,
                    DEFAULT_SYSTEM_TRANSITION,
                    null);
        }
    }

    static final class LaunchPayload {
        final String source;
        final boolean hasParams;
        final Object params;
        final String action;
        final String text;
        final String subject;
        final Options options;

        LaunchPayload(
                String source,
                boolean hasParams,
                Object params,
                String action,
                String text,
                String subject,
                Options options) {
            this.source = nonBlankOrDefault(source, DEFAULT_SOURCE);
            this.hasParams = hasParams;
            this.params = params;
            this.action = nonBlankOrNull(action);
            this.text = nonEmptyOrNull(text);
            this.subject = nonEmptyOrNull(subject);
            this.options = options != null ? options : Options.defaults();
        }
    }

    static LaunchPayload decodeLaunch(String sourceExtra, String paramsJsonExtra, String optionsJsonExtra) {
        return decodeLaunch(sourceExtra, paramsJsonExtra, optionsJsonExtra, null, null, null, null);
    }

    static LaunchPayload decodeLaunch(
            String sourceExtra,
            String paramsJsonExtra,
            String optionsJsonExtra,
            String intentAction,
            String processTextExtra,
            String textExtra,
            String subjectExtra) {
        String action = nonBlankOrNull(intentAction);
        String source = resolveSource(sourceExtra, action);
        boolean hasParams = false;
        Object params = null;
        if (paramsJsonExtra != null && !paramsJsonExtra.trim().isEmpty()) {
            try {
                params = parseJson(paramsJsonExtra);
                hasParams = true;
            } catch (IllegalArgumentException ignored) {
                hasParams = false;
                params = null;
            }
        }
        String text = nonEmptyOrNull(processTextExtra);
        if (text == null) {
            text = nonEmptyOrNull(textExtra);
        }
        String subject = nonEmptyOrNull(subjectExtra);
        Options options = decodeOptionsJson(optionsJsonExtra);
        return new LaunchPayload(source, hasParams, params, action, text, subject, options);
    }

    static String encodeOptionsJson(Options options) {
        Options effective = options != null ? options : Options.defaults();
        Map<String, Object> map = new LinkedHashMap<>();
        map.put("blur", effective.blur);
        map.put("blurRadiusDp", (double) effective.blurRadiusDp);
        map.put("blurInMs", (long) effective.blurInMs);
        map.put("blurOutMs", (long) effective.blurOutMs);
        map.put("dimAmount", (double) effective.dimAmount);
        map.put("statusBarAppearance", effective.statusBarAppearance);
        map.put("navigationBarAppearance", effective.navigationBarAppearance);
        map.put("softInputMode", effective.softInputMode);
        map.put("showWhenLocked", effective.showWhenLocked);
        map.put("closeOnStop", effective.closeOnStop);
        map.put("systemTransition", effective.systemTransition);
        if (effective.devServerUrl != null) {
            map.put("devServerUrl", effective.devServerUrl);
        }
        return stringifyJson(map);
    }

    static Options decodeOptionsJson(String json) {
        if (json == null || json.trim().isEmpty()) {
            return Options.defaults();
        }
        Object parsed;
        try {
            parsed = parseJson(json);
        } catch (IllegalArgumentException ignored) {
            return Options.defaults();
        }
        if (!(parsed instanceof Map<?, ?>)) {
            return Options.defaults();
        }
        @SuppressWarnings("unchecked")
        Map<String, Object> map = (Map<String, Object>) parsed;
        return new Options(
                boolOrDefault(map, "blur", DEFAULT_BLUR),
                floatOrDefault(map, "blurRadiusDp", DEFAULT_BLUR_RADIUS_DP),
                intOrDefault(map, "blurInMs", DEFAULT_BLUR_IN_MS),
                intOrDefault(map, "blurOutMs", DEFAULT_BLUR_OUT_MS),
                floatOrDefault(map, "dimAmount", DEFAULT_DIM_AMOUNT),
                stringOrDefault(map, "statusBarAppearance", DEFAULT_BAR_APPEARANCE),
                stringOrDefault(map, "navigationBarAppearance", DEFAULT_BAR_APPEARANCE),
                stringOrDefault(map, "softInputMode", DEFAULT_SOFT_INPUT_MODE),
                boolOrDefault(map, "showWhenLocked", DEFAULT_SHOW_WHEN_LOCKED),
                boolOrDefault(map, "closeOnStop", DEFAULT_CLOSE_ON_STOP),
                boolOrDefault(map, "systemTransition", DEFAULT_SYSTEM_TRANSITION),
                stringOrDefault(map, "devServerUrl", null));
    }

    static Map<String, Object> buildHostParams(String panelId, LaunchPayload payload, boolean blurEnabled) {
        Map<String, Object> ns = new LinkedHashMap<>();
        ns.put("id", panelId);
        ns.put("source", payload.source);
        ns.put("blurEnabled", blurEnabled);
        if (payload.hasParams) {
            ns.put("params", payload.params);
        }
        if (payload.action != null) {
            ns.put("action", payload.action);
        }
        if (payload.text != null) {
            ns.put("text", payload.text);
        }
        if (payload.subject != null) {
            ns.put("subject", payload.subject);
        }
        Map<String, Object> root = new LinkedHashMap<>();
        root.put(PANEL_NAMESPACE_KEY, ns);
        return root;
    }

    static LaunchMode resolveLaunchMode(boolean isRustApp, boolean hasAssetBundle) {
        if (isRustApp) {
            return LaunchMode.RUST_APP;
        }
        if (hasAssetBundle) {
            return LaunchMode.ASSET_BUNDLE;
        }
        return LaunchMode.DEV_SERVER;
    }

    static String resolveDevServerUrl(String configuredUrl) {
        String trimmed = nonBlankOrNull(configuredUrl);
        return trimmed != null ? trimmed : DEFAULT_DEV_SERVER_URL;
    }

    private static float clampNonNegative(float value) {
        return Float.isFinite(value) ? Math.max(0.0f, value) : 0.0f;
    }

    private static float clampUnit(float value) {
        if (!Float.isFinite(value)) {
            return 0.0f;
        }
        return Math.max(0.0f, Math.min(1.0f, value));
    }

    private static String nonBlankOrDefault(String value, String fallback) {
        String trimmed = nonBlankOrNull(value);
        return trimmed != null ? trimmed : fallback;
    }

    private static String normalizeSoftInputMode(String value) {
        String mode = nonBlankOrDefault(value, DEFAULT_SOFT_INPUT_MODE);
        if (SOFT_INPUT_ADJUST_PAN.equals(mode)
                || SOFT_INPUT_ADJUST_NOTHING.equals(mode)
                || SOFT_INPUT_ADJUST_RESIZE.equals(mode)) {
            return mode;
        }
        return DEFAULT_SOFT_INPUT_MODE;
    }

    private static String resolveSource(String sourceExtra, String action) {
        String explicit = nonBlankOrNull(sourceExtra);
        if (explicit != null) {
            return explicit;
        }
        if (ACTION_PROCESS_TEXT.equals(action)) {
            return SOURCE_PROCESS_TEXT;
        }
        if (ACTION_SEND.equals(action)) {
            return SOURCE_SHARE;
        }
        if (action != null) {
            return SOURCE_EXTERNAL;
        }
        return DEFAULT_SOURCE;
    }

    private static String nonEmptyOrNull(String value) {
        return value != null && !value.isEmpty() ? value : null;
    }

    private static String nonBlankOrNull(String value) {
        if (value == null) {
            return null;
        }
        String trimmed = value.trim();
        return trimmed.isEmpty() ? null : trimmed;
    }

    private static boolean boolOrDefault(Map<String, Object> map, String key, boolean fallback) {
        Object value = map.get(key);
        return value instanceof Boolean ? (Boolean) value : fallback;
    }

    private static float floatOrDefault(Map<String, Object> map, String key, float fallback) {
        Object value = map.get(key);
        if (value instanceof Number) {
            return ((Number) value).floatValue();
        }
        return fallback;
    }

    private static int intOrDefault(Map<String, Object> map, String key, int fallback) {
        Object value = map.get(key);
        if (value instanceof Number) {
            double d = ((Number) value).doubleValue();
            if (!Double.isFinite(d)) {
                return fallback;
            }
            if (d <= 0.0) {
                return 0;
            }
            if (d >= Integer.MAX_VALUE) {
                return Integer.MAX_VALUE;
            }
            return (int) Math.round(d);
        }
        return fallback;
    }

    private static String stringOrDefault(Map<String, Object> map, String key, String fallback) {
        Object value = map.get(key);
        return value instanceof String ? (String) value : fallback;
    }

    // --- Minimal pure-JDK RFC-8259 JSON codec ---------------------------------

    static String stringifyJson(Object value) {
        StringBuilder out = new StringBuilder();
        writeJson(out, value);
        return out.toString();
    }

    private static void writeJson(StringBuilder out, Object value) {
        if (value == null) {
            out.append("null");
        } else if (value instanceof Boolean) {
            out.append(((Boolean) value) ? "true" : "false");
        } else if (value instanceof Number) {
            double d = ((Number) value).doubleValue();
            if (!Double.isFinite(d)) {
                out.append("null");
            } else if (value instanceof Integer || value instanceof Long || value instanceof Short || value instanceof Byte) {
                out.append(value.toString());
            } else {
                out.append(Double.toString(d));
            }
        } else if (value instanceof CharSequence) {
            writeJsonString(out, value.toString());
        } else if (value instanceof Map<?, ?>) {
            out.append('{');
            boolean first = true;
            for (Map.Entry<?, ?> entry : ((Map<?, ?>) value).entrySet()) {
                if (!(entry.getKey() instanceof String)) {
                    continue;
                }
                if (!first) {
                    out.append(',');
                }
                first = false;
                writeJsonString(out, (String) entry.getKey());
                out.append(':');
                writeJson(out, entry.getValue());
            }
            out.append('}');
        } else if (value instanceof List<?>) {
            out.append('[');
            List<?> list = (List<?>) value;
            for (int i = 0; i < list.size(); i++) {
                if (i > 0) {
                    out.append(',');
                }
                writeJson(out, list.get(i));
            }
            out.append(']');
        } else {
            out.append("null");
        }
    }

    private static void writeJsonString(StringBuilder out, String value) {
        out.append('"');
        for (int i = 0; i < value.length(); i++) {
            char c = value.charAt(i);
            switch (c) {
                case '"': out.append("\\\""); break;
                case '\\': out.append("\\\\"); break;
                case '\b': out.append("\\b"); break;
                case '\f': out.append("\\f"); break;
                case '\n': out.append("\\n"); break;
                case '\r': out.append("\\r"); break;
                case '\t': out.append("\\t"); break;
                default:
                    if (c < 0x20) {
                        out.append(String.format("\\u%04x", (int) c));
                    } else {
                        out.append(c);
                    }
                    break;
            }
        }
        out.append('"');
    }

    static Object parseJson(String input) {
        if (input == null) {
            throw new IllegalArgumentException("JSON input is null");
        }
        JsonParser parser = new JsonParser(input);
        Object value = parser.parseValue();
        parser.skipWhitespace();
        if (!parser.isAtEnd()) {
            throw new IllegalArgumentException("Unexpected trailing JSON content at index " + parser.pos);
        }
        return value;
    }

    private static final class JsonParser {
        private final String input;
        private int pos;

        JsonParser(String input) {
            this.input = input;
        }

        boolean isAtEnd() {
            return pos >= input.length();
        }

        void skipWhitespace() {
            while (!isAtEnd()) {
                char c = input.charAt(pos);
                if (c == ' ' || c == '\t' || c == '\n' || c == '\r') {
                    pos++;
                } else {
                    break;
                }
            }
        }

        Object parseValue() {
            skipWhitespace();
            if (isAtEnd()) {
                throw new IllegalArgumentException("Unexpected end of JSON input");
            }
            char c = input.charAt(pos);
            if (c == '{') {
                return parseObject();
            }
            if (c == '[') {
                return parseArray();
            }
            if (c == '"') {
                return parseString();
            }
            if (c == 't') {
                expectLiteral("true");
                return Boolean.TRUE;
            }
            if (c == 'f') {
                expectLiteral("false");
                return Boolean.FALSE;
            }
            if (c == 'n') {
                expectLiteral("null");
                return null;
            }
            if (c == '-' || (c >= '0' && c <= '9')) {
                return parseNumber();
            }
            throw new IllegalArgumentException("Unexpected character '" + c + "' at index " + pos);
        }

        private Map<String, Object> parseObject() {
            pos++; // '{'
            Map<String, Object> map = new LinkedHashMap<>();
            skipWhitespace();
            if (peek('}')) {
                pos++;
                return map;
            }
            while (true) {
                skipWhitespace();
                if (!peek('"')) {
                    throw new IllegalArgumentException("Expected string key at index " + pos);
                }
                String key = parseString();
                skipWhitespace();
                expectChar(':');
                Object value = parseValue();
                map.put(key, value);
                skipWhitespace();
                if (peek('}')) {
                    pos++;
                    return map;
                }
                expectChar(',');
            }
        }

        private List<Object> parseArray() {
            pos++; // '['
            List<Object> list = new ArrayList<>();
            skipWhitespace();
            if (peek(']')) {
                pos++;
                return list;
            }
            while (true) {
                list.add(parseValue());
                skipWhitespace();
                if (peek(']')) {
                    pos++;
                    return list;
                }
                expectChar(',');
            }
        }

        private String parseString() {
            pos++; // '"'
            StringBuilder out = new StringBuilder();
            while (!isAtEnd()) {
                char c = input.charAt(pos++);
                if (c == '"') {
                    return out.toString();
                }
                if (c == '\\') {
                    if (isAtEnd()) {
                        throw new IllegalArgumentException("Unterminated escape sequence");
                    }
                    char esc = input.charAt(pos++);
                    switch (esc) {
                        case '"': out.append('"'); break;
                        case '\\': out.append('\\'); break;
                        case '/': out.append('/'); break;
                        case 'b': out.append('\b'); break;
                        case 'f': out.append('\f'); break;
                        case 'n': out.append('\n'); break;
                        case 'r': out.append('\r'); break;
                        case 't': out.append('\t'); break;
                        case 'u': out.append(parseUnicodeEscape()); break;
                        default:
                            throw new IllegalArgumentException("Invalid escape '\\" + esc + "'");
                    }
                } else if (c < 0x20) {
                    throw new IllegalArgumentException("Unescaped control character in JSON string");
                } else {
                    out.append(c);
                }
            }
            throw new IllegalArgumentException("Unterminated JSON string");
        }

        private char parseUnicodeEscape() {
            if (pos + 4 > input.length()) {
                throw new IllegalArgumentException("Truncated unicode escape");
            }
            String hex = input.substring(pos, pos + 4);
            pos += 4;
            try {
                return (char) Integer.parseInt(hex, 16);
            } catch (NumberFormatException e) {
                throw new IllegalArgumentException("Invalid unicode escape: \\u" + hex, e);
            }
        }

        private Number parseNumber() {
            int start = pos;
            boolean isFloat = false;
            if (peek('-')) {
                pos++;
            }
            if (isAtEnd()) {
                throw new IllegalArgumentException("Invalid JSON number at index " + start);
            }
            if (peek('0')) {
                pos++;
            } else if (input.charAt(pos) >= '1' && input.charAt(pos) <= '9') {
                while (!isAtEnd() && isDigit(input.charAt(pos))) {
                    pos++;
                }
            } else {
                throw new IllegalArgumentException("Invalid JSON number at index " + start);
            }
            if (peek('.')) {
                isFloat = true;
                pos++;
                if (isAtEnd() || !isDigit(input.charAt(pos))) {
                    throw new IllegalArgumentException("Invalid fraction in JSON number at index " + start);
                }
                while (!isAtEnd() && isDigit(input.charAt(pos))) {
                    pos++;
                }
            }
            if (peek('e') || peek('E')) {
                isFloat = true;
                pos++;
                if (peek('+') || peek('-')) {
                    pos++;
                }
                if (isAtEnd() || !isDigit(input.charAt(pos))) {
                    throw new IllegalArgumentException("Invalid exponent in JSON number at index " + start);
                }
                while (!isAtEnd() && isDigit(input.charAt(pos))) {
                    pos++;
                }
            }
            String token = input.substring(start, pos);
            try {
                if (isFloat) {
                    double d = Double.parseDouble(token);
                    if (!Double.isFinite(d)) {
                        throw new IllegalArgumentException("Non-finite JSON number: " + token);
                    }
                    return d;
                }
                try {
                    return Long.parseLong(token);
                } catch (NumberFormatException overflow) {
                    return Double.parseDouble(token);
                }
            } catch (NumberFormatException e) {
                throw new IllegalArgumentException("Invalid JSON number: " + token, e);
            }
        }

        private void expectLiteral(String literal) {
            if (!input.startsWith(literal, pos)) {
                throw new IllegalArgumentException("Expected '" + literal + "' at index " + pos);
            }
            pos += literal.length();
        }

        private void expectChar(char expected) {
            if (isAtEnd() || input.charAt(pos) != expected) {
                throw new IllegalArgumentException("Expected '" + expected + "' at index " + pos);
            }
            pos++;
        }

        private boolean peek(char c) {
            return !isAtEnd() && input.charAt(pos) == c;
        }

        private static boolean isDigit(char c) {
            return c >= '0' && c <= '9';
        }
    }
}
