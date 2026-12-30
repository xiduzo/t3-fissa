# crates/fissa-mobile/src/android.rs finds this class and its six native
# methods by name (ADR-0003, ADR-0010). A release build that renames or
# drops one breaks the app at the first call, and nothing says so before.
-keep class com.fissa.node.FissaNodeModule {
    private static native java.lang.String nativeCall(java.lang.String, java.lang.String);
    private static native int nativeAbiVersion();
    private static native java.lang.String nativeNext(java.lang.String, int);
    private static native int nativeLinkReceived(long, byte[], int);
    private static native int nativeLinkNext(long, byte[], int);
    private static native java.lang.String nativeRadioNext(int);
}
