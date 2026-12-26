package io.github.dohex.nsh.panel;

import java.lang.ref.WeakReference;

/**
 * Pure-JDK tests for {@link PanelSessionRegistry}.
 */
public final class PanelSessionRegistryTest {
    public static void main(String[] args) {
        testUniqueIdsAndLookup();
        testSingleInstanceReplacementPreservesNewerActive();
        testUnregisterActiveFallsBackOrClears();
        testDoubleUnregisterIsIdempotent();
        testClearedWeakReferenceIsPruned();
        testClearRemovesAllSessions();
        System.out.println("PanelSessionRegistryTest: ok");
    }

    private static void testUniqueIdsAndLookup() {
        PanelSessionRegistry<Object> registry = new PanelSessionRegistry<>();
        check("initially empty", registry.liveCount() == 0);
        check("initially no active id", registry.activePanelId() == null);
        check("initially no active host", registry.active() == null);

        Object hostA = new Object();
        String idA = registry.register(hostA);
        check("first id is panel-1", "panel-1".equals(idA));
        check("lookup returns hostA", registry.get(idA) == hostA);
        check("activePanelId is idA", idA.equals(registry.activePanelId()));
        check("active returns hostA", registry.active() == hostA);
        check("idOf hostA returns idA", idA.equals(registry.idOf(hostA)));
        check("idOf unknown returns null", registry.idOf(new Object()) == null);
        check("get unknown returns null", registry.get("panel-999") == null);
        check("get null returns null", registry.get(null) == null);
        check("liveCount is 1", registry.liveCount() == 1);

        Object hostB = new Object();
        String idB = registry.register(hostB);
        check("second id is unique", !idA.equals(idB) && "panel-2".equals(idB));
        check("liveCount is 2", registry.liveCount() == 2);
        check("activePanelId moved to idB", idB.equals(registry.activePanelId()));
    }

    private static void testSingleInstanceReplacementPreservesNewerActive() {
        PanelSessionRegistry<Object> registry = new PanelSessionRegistry<>();
        Object first = new Object();
        Object second = new Object();
        String idFirst = registry.register(first);
        String idSecond = registry.register(second);

        check("unregister stale session returns true", registry.unregister(idFirst));
        check("stale session removed", registry.get(idFirst) == null);
        check("newer session stays active id", idSecond.equals(registry.activePanelId()));
        check("newer session stays active host", registry.active() == second);
        check("liveCount is 1", registry.liveCount() == 1);
    }

    private static void testUnregisterActiveFallsBackOrClears() {
        PanelSessionRegistry<Object> registry = new PanelSessionRegistry<>();
        Object first = new Object();
        Object second = new Object();
        String idFirst = registry.register(first);
        String idSecond = registry.register(second);

        check("unregister active returns true", registry.unregister(idSecond));
        check("falls back to remaining live session id", idFirst.equals(registry.activePanelId()));
        check("falls back to remaining live session host", registry.active() == first);
        check("liveCount is 1", registry.liveCount() == 1);

        check("unregister last returns true", registry.unregister(idFirst));
        check("active id is null when empty", registry.activePanelId() == null);
        check("active host is null when empty", registry.active() == null);
        check("liveCount is 0", registry.liveCount() == 0);
    }

    private static void testDoubleUnregisterIsIdempotent() {
        PanelSessionRegistry<Object> registry = new PanelSessionRegistry<>();
        String id = registry.register(new Object());
        check("first unregister returns true", registry.unregister(id));
        check("second unregister returns false", !registry.unregister(id));
        check("null unregister returns false", !registry.unregister(null));
    }

    private static void testClearedWeakReferenceIsPruned() {
        PanelSessionRegistry<Object> registry = new PanelSessionRegistry<>();
        Object first = new Object();
        Object second = new Object();
        WeakReference<Object> refFirst = new WeakReference<>(first);
        WeakReference<Object> refSecond = new WeakReference<>(second);
        String idFirst = registry.registerReference(refFirst);
        String idSecond = registry.registerReference(refSecond);

        refSecond.clear();
        check("active falls back when active weak ref cleared", registry.active() == first);
        check("activePanelId falls back to idFirst", idFirst.equals(registry.activePanelId()));
        check("cleared entry lookup is null", registry.get(idSecond) == null);
        check("liveCount pruned dead ref", registry.liveCount() == 1);

        refFirst.clear();
        check("idOf returns null after clear", registry.idOf(first) == null);
        check("active is null when all cleared", registry.active() == null);
        check("activePanelId is null when all cleared", registry.activePanelId() == null);
        check("liveCount is 0 after pruning", registry.liveCount() == 0);
    }

    private static void testClearRemovesAllSessions() {
        PanelSessionRegistry<Object> registry = new PanelSessionRegistry<>();
        registry.register(new Object());
        registry.register(new Object());
        registry.clear();
        check("liveCount is 0 after clear", registry.liveCount() == 0);
        check("activePanelId is null after clear", registry.activePanelId() == null);
        check("active is null after clear", registry.active() == null);
    }

    private static void check(String what, boolean ok) {
        if (!ok) {
            throw new AssertionError(what);
        }
    }
}
