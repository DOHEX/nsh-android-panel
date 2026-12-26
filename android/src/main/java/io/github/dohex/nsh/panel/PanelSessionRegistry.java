package io.github.dohex.nsh.panel;

import java.lang.ref.WeakReference;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.concurrent.atomic.AtomicLong;

/**
 * Thread-safe registry mapping unique {@code panelId} strings to {@link WeakReference}s of live
 * panel hosts, keeping single-instance cleanup safe when an older instance destroys after a newer
 * one has already registered.
 *
 * @param <T> host type (e.g. {@code PanelActivity})
 */
final class PanelSessionRegistry<T> {
    private final AtomicLong nextId = new AtomicLong(1);
    private final Map<String, WeakReference<T>> sessions = new LinkedHashMap<>();
    private String activeId;

    synchronized String register(T host) {
        if (host == null) {
            throw new IllegalArgumentException("panel host must not be null");
        }
        return registerReference(new WeakReference<>(host));
    }

    synchronized String registerReference(WeakReference<T> ref) {
        if (ref == null || ref.get() == null) {
            throw new IllegalArgumentException("panel host reference must be live");
        }
        pruneDead();
        String panelId = "panel-" + nextId.getAndIncrement();
        sessions.put(panelId, ref);
        activeId = panelId;
        return panelId;
    }

    synchronized T get(String panelId) {
        if (panelId == null) {
            return null;
        }
        WeakReference<T> ref = sessions.get(panelId);
        if (ref == null) {
            return null;
        }
        T host = ref.get();
        if (host == null) {
            sessions.remove(panelId);
            if (panelId.equals(activeId)) {
                activeId = findMostRecentLiveId();
            }
        }
        return host;
    }

    synchronized String activePanelId() {
        refreshActive();
        return activeId;
    }

    synchronized T active() {
        refreshActive();
        if (activeId == null) {
            return null;
        }
        WeakReference<T> ref = sessions.get(activeId);
        return ref != null ? ref.get() : null;
    }

    synchronized String idOf(T host) {
        if (host == null) {
            return null;
        }
        String found = null;
        Iterator<Map.Entry<String, WeakReference<T>>> it = sessions.entrySet().iterator();
        while (it.hasNext()) {
            Map.Entry<String, WeakReference<T>> entry = it.next();
            T referent = entry.getValue().get();
            if (referent == null) {
                it.remove();
            } else if (referent == host) {
                found = entry.getKey();
            }
        }
        refreshActive();
        return found;
    }

    synchronized boolean unregister(String panelId) {
        if (panelId == null) {
            return false;
        }
        WeakReference<T> removed = sessions.remove(panelId);
        if (panelId.equals(activeId)) {
            activeId = findMostRecentLiveId();
        }
        return removed != null;
    }

    synchronized int liveCount() {
        pruneDead();
        return sessions.size();
    }

    synchronized void clear() {
        sessions.clear();
        activeId = null;
    }

    private void refreshActive() {
        if (activeId != null) {
            WeakReference<T> ref = sessions.get(activeId);
            if (ref != null && ref.get() != null) {
                return;
            }
            sessions.remove(activeId);
        }
        activeId = findMostRecentLiveId();
    }

    private String findMostRecentLiveId() {
        String latest = null;
        Iterator<Map.Entry<String, WeakReference<T>>> it = sessions.entrySet().iterator();
        while (it.hasNext()) {
            Map.Entry<String, WeakReference<T>> entry = it.next();
            if (entry.getValue().get() == null) {
                it.remove();
            } else {
                latest = entry.getKey();
            }
        }
        return latest;
    }

    private void pruneDead() {
        Iterator<Map.Entry<String, WeakReference<T>>> it = sessions.entrySet().iterator();
        while (it.hasNext()) {
            Map.Entry<String, WeakReference<T>> entry = it.next();
            if (entry.getValue().get() == null) {
                it.remove();
            }
        }
        if (activeId != null && !sessions.containsKey(activeId)) {
            activeId = findMostRecentLiveId();
        }
    }
}
