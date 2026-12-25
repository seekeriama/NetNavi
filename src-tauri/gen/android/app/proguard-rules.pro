# Add project specific ProGuard rules here.
# You can control the set of applied configuration files using the
# proguardFiles setting in build.gradle.
#
# For more details, see
#   http://developer.android.com/guide/developing/tools/proguard.html

# If your project uses WebView with JS, uncomment the following
# and specify the fully qualified class name to the JavaScript interface
# class:
#-keepclassmembers class fqcn.of.javascript.interface.for.webview {
#   public *;
#}

# Uncomment this to preserve the line number information for
# debugging stack traces.
#-keepattributes SourceFile,LineNumberTable

# If you keep the line number information, uncomment this to
# hide the original source file name.
#-renamesourcefileattribute SourceFile# Được tạo từ Rust qua JNI nên R8 không thấy chỗ dùng.
-keep class vn.personal.netnavi.KeysPlugin { *; }
-keep class vn.personal.netnavi.KeyArgs { *; }
-keep class vn.personal.netnavi.VoicePlugin { *; }
-keep class vn.personal.netnavi.SpeakArgs { *; }
-keep class vn.personal.netnavi.ListenArgs { *; }
-keep class vn.personal.netnavi.FloatPlugin { *; }
-keep class vn.personal.netnavi.FloatArgs { *; }
-keep class vn.personal.netnavi.LineArgs { *; }
-keep class vn.personal.netnavi.PhonePlugin { *; }
-keep class vn.personal.netnavi.PocketPlugin { *; }
-keep class vn.personal.netnavi.ThinkArgs { *; }
# Mã C++ của LiteRT-LM gọi ngược vào các lớp này, thư viện không kèm quy tắc giữ lại.
-keep class com.google.ai.edge.litertlm.** { *; }
