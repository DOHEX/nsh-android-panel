package io.github.dohex.nsh.panel;

/**
 * Runner executing all pure JDK unit tests under android/tests.
 */
public final class RunAllTests {
    public static void main(String[] args) {
        System.out.println("Running pure JDK unit tests...");
        PanelSessionRegistryTest.main(args);
        PanelOptionsHelperTest.main(args);
        PanelParamsHandoffTest.main(args);
        PanelExternalIntentTest.main(args);
        System.out.println("All pure JDK unit tests passed successfully!");
    }
}
