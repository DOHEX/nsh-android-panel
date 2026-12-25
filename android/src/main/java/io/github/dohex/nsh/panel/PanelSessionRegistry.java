package io.github.dohex.nsh.panel;

import java.lang.ref.WeakReference;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicLong;

/**
 * Thread-safe registry mapping panel IDs to weak references of panel session activities,
 * tracking the currently active single-instance panel session and presenting activity.
 */
public final class PanelSessionRegistry {

    private static final AtomicLong ID_COUNTER = new AtomicLong(0);
    private static final Map<String, WeakReference<Object>> SESSIONS = new ConcurrentHashMap<>();
    private static volatile String activePanelId = null;
    private static volatile WeakReference<Object> presentingActivityRef = null;

    private PanelSessionRegistry() {}

    /**
     * Allocates a unique panel ID and registers the session.
     *
     * @param session the panel session instance (e.g. PanelActivity)
     * @return the unique allocated panel ID
     */
    public static String allocate(Object session) {
        String id = "panel-" + ID_COUNTER.incrementAndGet();
        register(id, session);
        return id;
    }

    /**
     * Registers a session under a specific panel ID and sets it as the active session.
     *
     * @param panelId the panel ID
     * @param session the panel session instance
     */
    public static void register(String panelId, Object session) {
        if (panelId == null || session == null) {
            return;
        }
        SESSIONS.put(panelId, new WeakReference<>(session));
        activePanelId = panelId;
    }

    /**
     * Unregisters a panel session and clears the active session if it matches.
     *
     * @param panelId the panel ID to unregister
     */
    public static void unregister(String panelId) {
        if (panelId == null) {
            return;
        }
        SESSIONS.remove(panelId);
        if (panelId.equals(activePanelId)) {
            activePanelId = null;
        }
    }

    /**
     * Retrieves the session instance for the given panel ID, or null if missing or collected.
     *
     * @param panelId the panel ID
     * @return the session instance, or null
     */
    @SuppressWarnings("unchecked")
    public static <T> T get(String panelId) {
        if (panelId == null) {
            return null;
        }
        WeakReference<Object> ref = SESSIONS.get(panelId);
        if (ref == null) {
            return null;
        }
        Object obj = ref.get();
        if (obj == null) {
            SESSIONS.remove(panelId);
            if (panelId.equals(activePanelId)) {
                activePanelId = null;
            }
            return null;
        }
        return (T) obj;
    }

    /**
     * Returns the currently active panel session ID, or null if none active.
     */
    public static String getActivePanelId() {
        String id = activePanelId;
        if (id == null) {
            return null;
        }
        // Verify session is still alive
        if (get(id) == null) {
            activePanelId = null;
            return null;
        }
        return id;
    }

    /**
     * Returns the currently active panel session instance, or null if none active.
     */
    public static <T> T getActiveSession() {
        String id = getActivePanelId();
        if (id == null) {
            return null;
        }
        return get(id);
    }

    /**
     * Sets the presenting activity initiating panel sessions.
     */
    public static void setPresentingActivity(Object activity) {
        presentingActivityRef = (activity != null) ? new WeakReference<>(activity) : null;
    }

    /**
     * Retrieves the presenting activity, or null if missing or collected.
     */
    @SuppressWarnings("unchecked")
    public static <T> T getPresentingActivity() {
        WeakReference<Object> ref = presentingActivityRef;
        if (ref == null) {
            return null;
        }
        Object obj = ref.get();
        if (obj == null) {
            presentingActivityRef = null;
            return null;
        }
        return (T) obj;
    }

    /**
     * Clears all registered sessions and state (primarily for test resets).
     */
    public static void clear() {
        SESSIONS.clear();
        activePanelId = null;
        presentingActivityRef = null;
    }
}
