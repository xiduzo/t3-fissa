# crates/fissa-mobile/src/android.rs finds this class and its five native
# methods by name (ADR-0003, ADR-0010). A release build that renames or
# drops one breaks the app at the first call, and nothing says so before.
-keep class com.fissa.node.FissaNodeModule {
    private native java.lang.String nativeCall(java.lang.String, java.lang.String);
    private native int nativeAbiVersion();
    private native int nativeLinkReceived(long, byte[], int);
    private native int nativeLinkNext(long, byte[], int);
    private native java.lang.String nativeRadioNext(int);
}
