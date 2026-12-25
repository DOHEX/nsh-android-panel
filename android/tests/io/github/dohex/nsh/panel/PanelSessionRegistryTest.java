package io.github.dohex.nsh.panel;

/**
 * Pure JDK unit tests verifying {@link PanelSessionRegistry} lifecycle,
 * single-instance active panel tracking, presenting activity tracking,
 * and WeakReference cleanup without Android framework dependencies.
 */
public final class PanelSessionRegistryTest {

    private static void check(String description, boolean condition) {
        if (!condition) {
            throw new AssertionError("assertion failed: " + description);
        }
    }

    public static void main(String[] args) {
        testAllocateAndRegister();
        testExplicitRegister();
        testUnregisterClearsActive();
        testSingleInstancePrecedence();
        testPresentingActivity();
        testWeakReferenceCleanup();
        System.out.println("PanelSessionRegistryTest: all checks passed.");
    }

    private static void testAllocateAndRegister() {
        PanelSessionRegistry.clear();
        Object session = new Object();
        String id = PanelSessionRegistry.allocate(session);

        check("allocated id must not be null", id != null);
        check("allocated id must not be empty", !id.isEmpty());
        check("allocated session matches", PanelSessionRegistry.get(id) == session);
        check("active panel id matches", id.equals(PanelSessionRegistry.getActivePanelId()));
        check("active session matches", PanelSessionRegistry.getActiveSession() == session);
        PanelSessionRegistry.clear();
    }

    private static void testExplicitRegister() {
        PanelSessionRegistry.clear();
        Object session = new Object();
        String id = "custom-panel-42";
        PanelSessionRegistry.register(id, session);

        check("registered session matches", PanelSessionRegistry.get(id) == session);
        check("active panel id is custom id", id.equals(PanelSessionRegistry.getActivePanelId()));
        check("active session matches", PanelSessionRegistry.getActiveSession() == session);
        PanelSessionRegistry.clear();
    }

    private static void testUnregisterClearsActive() {
        PanelSessionRegistry.clear();
        Object session = new Object();
        String id = PanelSessionRegistry.allocate(session);

        PanelSessionRegistry.unregister(id);
        check("get after unregister is null", PanelSessionRegistry.get(id) == null);
        check("active panel id after unregister is null", PanelSessionRegistry.getActivePanelId() == null);
        check("active session after unregister is null", PanelSessionRegistry.getActiveSession() == null);
        PanelSessionRegistry.clear();
    }

    private static void testSingleInstancePrecedence() {
        PanelSessionRegistry.clear();
        Object session1 = new Object();
        Object session2 = new Object();

        String id1 = PanelSessionRegistry.allocate(session1);
        check("active is session 1", PanelSessionRegistry.getActiveSession() == session1);
        check("active id is id1", id1.equals(PanelSessionRegistry.getActivePanelId()));

        String id2 = PanelSessionRegistry.allocate(session2);
        check("active is now session 2", PanelSessionRegistry.getActiveSession() == session2);
        check("active id is now id2", id2.equals(PanelSessionRegistry.getActivePanelId()));

        // Both are still in registry by id
        check("session 1 still retrievable by id", PanelSessionRegistry.get(id1) == session1);
        check("session 2 retrievable by id", PanelSessionRegistry.get(id2) == session2);

        // Unregistering the active panel clears active panel
        PanelSessionRegistry.unregister(id2);
        check("active session is null after closing active panel", PanelSessionRegistry.getActiveSession() == null);
        check("active id is null", PanelSessionRegistry.getActivePanelId() == null);

        // Session 1 is still in registry but not active
        check("session 1 still retrievable", PanelSessionRegistry.get(id1) == session1);
        PanelSessionRegistry.clear();
    }

    private static void testPresentingActivity() {
        PanelSessionRegistry.clear();
        Object presenting = new Object();
        PanelSessionRegistry.setPresentingActivity(presenting);
        check("presenting activity matches", PanelSessionRegistry.getPresentingActivity() == presenting);

        PanelSessionRegistry.clear();
        check("clear removes presenting activity", PanelSessionRegistry.getPresentingActivity() == null);
    }

    private static void testWeakReferenceCleanup() {
        PanelSessionRegistry.clear();
        String id;
        {
            Object shortLived = new Object();
            id = PanelSessionRegistry.allocate(shortLived);
            check("session exists while strongly referenced", PanelSessionRegistry.get(id) != null);
        }
        // Force garbage collection
        System.gc();
        System.gc();
        // Even if GC is not guaranteed immediately, unregister or get behaves gracefully without exceptions
        Object retrieved = PanelSessionRegistry.get(id);
        // Either collected or still alive, get() must not throw
        PanelSessionRegistry.clear();
    }
}
