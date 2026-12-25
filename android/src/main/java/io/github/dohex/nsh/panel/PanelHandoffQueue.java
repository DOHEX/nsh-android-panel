package io.github.dohex.nsh.panel;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.function.Consumer;

/**
 * Thread-safe FIFO handoff channel queue buffering cold start navigation payloads
 * and dispatching immediately to active listeners without duplicate delivery.
 */
public class PanelHandoffQueue {

    private final List<String> queue = new ArrayList<>();
    private final List<Consumer<String>> listeners = new ArrayList<>();

    /**
     * Enqueues a handoff payload. If listeners are active, dispatches immediately;
     * otherwise buffers in FIFO order until a listener is registered.
     *
     * @param paramsJson serialized JSON string payload
     */
    public synchronized void enqueue(String paramsJson) {
        if (paramsJson == null) {
            paramsJson = "null";
        }
        if (listeners.isEmpty()) {
            queue.add(paramsJson);
        } else {
            for (Consumer<String> listener : listeners) {
                listener.accept(paramsJson);
            }
        }
    }

    /**
     * Registers a handoff listener. Drains any buffered cold start items to this
     * listener in FIFO order without duplicate delivery to other listeners.
     *
     * @param listener consumer receiving handoff JSON strings
     * @return a Runnable handle unregistering the listener when run
     */
    public synchronized Runnable registerListener(Consumer<String> listener) {
        Objects.requireNonNull(listener, "listener cannot be null");
        listeners.add(listener);

        if (!queue.isEmpty()) {
            List<String> drained = new ArrayList<>(queue);
            queue.clear();
            for (String item : drained) {
                listener.accept(item);
            }
        }

        return () -> {
            synchronized (PanelHandoffQueue.this) {
                listeners.remove(listener);
            }
        };
    }

    /**
     * Returns the number of currently buffered payloads in the queue.
     */
    public synchronized int size() {
        return queue.size();
    }

    /**
     * Whether there are active listeners currently registered.
     */
    public synchronized boolean hasListeners() {
        return !listeners.isEmpty();
    }

    /**
     * Clears all queued items and unregisters all listeners.
     */
    public synchronized void clear() {
        queue.clear();
        listeners.clear();
    }
}
