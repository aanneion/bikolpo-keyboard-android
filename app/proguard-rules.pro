# Preserve JNI bridge methods called from or calling into libbikolpo_jni.so
-keep class com.sajjadamin.bikolpo.core.nativebridge.BikolpoNativeBridge {
    *;
}

# Preserve Gson voice manifest & preferences DTOs
-keepattributes Signature,InnerClasses,EnclosingMethod
-keep class com.sajjadamin.bikolpo.core.voice.VoiceManifest { *; }
-keep class com.sajjadamin.bikolpo.core.voice.DetectorSpec { *; }
-keep class com.sajjadamin.bikolpo.core.voice.LanguagePackSpec { *; }
-keep class com.sajjadamin.bikolpo.core.voice.VoiceEventWord { *; }
