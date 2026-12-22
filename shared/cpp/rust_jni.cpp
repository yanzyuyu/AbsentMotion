#include <jni.h>
#include <cstdint>
#include <string>
#include <vector>

struct AmRustBuf {
    uint8_t* ptr;
    size_t len;
    size_t cap;
};

extern "C" {
AmRustBuf amrust_parse_xml_bin(const uint8_t* data, size_t len, size_t max_nodes, AmRustBuf* out_err);
AmRustBuf amrust_sanitize_zip_entry(const uint8_t* data, size_t len);
AmRustBuf amrust_extract_share_path(const uint8_t* data, size_t len);
AmRustBuf amrust_waveform_peaks(const int16_t* samples, size_t count, size_t channels, size_t buckets);
AmRustBuf amrust_detect_beats_ms(const int16_t* samples, size_t count, uint32_t sample_rate, size_t channels);
void amrust_free_buf(AmRustBuf buf);
}

#define JNI_FN(name) Java_app_absentmotion_rust_RustCore_##name

static jstring bufToJString(JNIEnv* env, AmRustBuf buf) {
    if (!buf.ptr || buf.len == 0) {
        amrust_free_buf(buf);
        return nullptr;
    }
    std::string text(reinterpret_cast<const char*>(buf.ptr), buf.len);
    amrust_free_buf(buf);
    return env->NewStringUTF(text.c_str());
}

extern "C" {

JNIEXPORT jbyteArray JNICALL JNI_FN(nativeParseXmlBin)(JNIEnv* env, jclass, jbyteArray xmlBytes, jint maxNodes) {
    if (!xmlBytes) return nullptr;
    const jsize n = env->GetArrayLength(xmlBytes);
    std::vector<uint8_t> input(static_cast<size_t>(n));
    if (n > 0) {
        env->GetByteArrayRegion(xmlBytes, 0, n, reinterpret_cast<jbyte*>(input.data()));
    }
    AmRustBuf err{nullptr, 0, 0};
    const size_t budget = maxNodes <= 0 ? 0 : static_cast<size_t>(maxNodes);
    AmRustBuf out = amrust_parse_xml_bin(input.data(), input.size(), budget, &err);
    if (!out.ptr) {
        std::string msg = err.ptr ? std::string(reinterpret_cast<const char*>(err.ptr), err.len) : "xml parse error";
        amrust_free_buf(err);
        if (jclass cls = env->FindClass("java/lang/IllegalArgumentException")) {
            env->ThrowNew(cls, msg.c_str());
        }
        return nullptr;
    }
    amrust_free_buf(err);
    jbyteArray result = env->NewByteArray(static_cast<jsize>(out.len));
    if (result) {
        env->SetByteArrayRegion(result, 0, static_cast<jsize>(out.len), reinterpret_cast<const jbyte*>(out.ptr));
    }
    amrust_free_buf(out);
    return result;
}

JNIEXPORT jstring JNICALL JNI_FN(nativeSanitizeZipEntry)(JNIEnv* env, jclass, jbyteArray raw) {
    if (!raw) return nullptr;
    const jsize n = env->GetArrayLength(raw);
    std::vector<uint8_t> input(static_cast<size_t>(n));
    if (n > 0) {
        env->GetByteArrayRegion(raw, 0, n, reinterpret_cast<jbyte*>(input.data()));
    }
    return bufToJString(env, amrust_sanitize_zip_entry(input.data(), input.size()));
}

JNIEXPORT jstring JNICALL JNI_FN(nativeExtractSharePath)(JNIEnv* env, jclass, jbyteArray raw) {
    if (!raw) return nullptr;
    const jsize n = env->GetArrayLength(raw);
    std::vector<uint8_t> input(static_cast<size_t>(n));
    if (n > 0) {
        env->GetByteArrayRegion(raw, 0, n, reinterpret_cast<jbyte*>(input.data()));
    }
    return bufToJString(env, amrust_extract_share_path(input.data(), input.size()));
}

JNIEXPORT jfloatArray JNICALL JNI_FN(nativeWaveformPeaks)(JNIEnv* env, jclass, jshortArray samples, jint channels, jint buckets) {
    if (!samples || buckets <= 0) return nullptr;
    const jsize n = env->GetArrayLength(samples);
    std::vector<int16_t> input(static_cast<size_t>(n));
    if (n > 0) {
        env->GetShortArrayRegion(samples, 0, n, reinterpret_cast<jshort*>(input.data()));
    }
    AmRustBuf out = amrust_waveform_peaks(input.data(), input.size(), static_cast<size_t>(channels < 1 ? 1 : channels), static_cast<size_t>(buckets));
    if (!out.ptr || out.len < 4) {
        amrust_free_buf(out);
        return nullptr;
    }
    const jsize count = static_cast<jsize>(out.len / 4);
    jfloatArray result = env->NewFloatArray(count);
    if (result) {
        env->SetFloatArrayRegion(result, 0, count, reinterpret_cast<const jfloat*>(out.ptr));
    }
    amrust_free_buf(out);
    return result;
}

JNIEXPORT jintArray JNICALL JNI_FN(nativeDetectBeatsMs)(JNIEnv* env, jclass, jshortArray samples, jint sampleRate, jint channels) {
    if (!samples || sampleRate <= 0) return nullptr;
    const jsize n = env->GetArrayLength(samples);
    std::vector<int16_t> input(static_cast<size_t>(n));
    if (n > 0) {
        env->GetShortArrayRegion(samples, 0, n, reinterpret_cast<jshort*>(input.data()));
    }
    AmRustBuf out = amrust_detect_beats_ms(input.data(), input.size(), static_cast<uint32_t>(sampleRate), static_cast<size_t>(channels < 1 ? 1 : channels));
    if (!out.ptr || out.len < 4) {
        amrust_free_buf(out);
        return env->NewIntArray(0);
    }
    const jsize count = static_cast<jsize>(out.len / 4);
    jintArray result = env->NewIntArray(count);
    if (result) {
        env->SetIntArrayRegion(result, 0, count, reinterpret_cast<const jint*>(out.ptr));
    }
    amrust_free_buf(out);
    return result;
}

}
