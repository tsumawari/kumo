# Keep JNI bridge methods called from Rust kumo-core
-keep class dev.kumo.mobile.core.KumoCoreNative { *; }
-keep class dev.kumo.mobile.core.** { *; }
-keep class com.google.ai.edge.litertlm.** { *; }
