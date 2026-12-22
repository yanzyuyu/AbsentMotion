package app.absentmotion.rust

import app.absentmotion.model.XmlNode
import java.nio.ByteBuffer
import java.nio.ByteOrder

object RustCore {
    val available: Boolean = runCatching {
        System.loadLibrary("amrust")
        true
    }.getOrDefault(false)

    fun parseXml(xml: String, maxNodes: Int): XmlNode? {
        if (!available) return null
        val bytes = nativeParseXmlBin(xml.toByteArray(Charsets.UTF_8), maxNodes) ?: return null
        val buffer = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
        return decodeNode(buffer)
    }

    fun sanitizeZipEntry(raw: String): String? {
        if (!available) return null
        return nativeSanitizeZipEntry(raw.toByteArray(Charsets.UTF_8))
    }

    fun extractSharePath(raw: String): String? {
        if (!available) return null
        return nativeExtractSharePath(raw.toByteArray(Charsets.UTF_8))
    }

    fun waveformPeaks(samples: ShortArray, channels: Int, buckets: Int): FloatArray? {
        if (!available || samples.isEmpty() || buckets <= 0) return null
        return nativeWaveformPeaks(samples, channels, buckets)
    }

    fun detectBeatsMs(samples: ShortArray, sampleRate: Int, channels: Int): IntArray? {
        if (!available || samples.isEmpty() || sampleRate <= 0) return null
        return nativeDetectBeatsMs(samples, sampleRate, channels)
    }

    private fun readString(buffer: ByteBuffer): String {
        val len = buffer.getInt()
        if (len <= 0) return ""
        val out = ByteArray(len)
        buffer.get(out)
        return String(out, Charsets.UTF_8)
    }

    private fun decodeNode(buffer: ByteBuffer): XmlNode {
        val name = readString(buffer)
        val attrCount = buffer.getInt()
        val attrs = when (attrCount) {
            0 -> emptyMap()
            1 -> mapOf(readString(buffer) to readString(buffer))
            else -> LinkedHashMap<String, String>(attrCount + attrCount / 3 + 1).apply {
                for (i in 0 until attrCount) {
                    put(readString(buffer), readString(buffer))
                }
            }
        }
        val text = readString(buffer)
        val childCount = buffer.getInt()
        if (childCount == 0) {
            return XmlNode(name, attrs, text = text)
        }
        val children = ArrayList<XmlNode>(childCount)
        for (i in 0 until childCount) {
            children.add(decodeNode(buffer))
        }
        return XmlNode(name, attrs, children)
    }

    @JvmStatic private external fun nativeParseXmlBin(xmlBytes: ByteArray, maxNodes: Int): ByteArray?
    @JvmStatic private external fun nativeSanitizeZipEntry(raw: ByteArray): String?
    @JvmStatic private external fun nativeExtractSharePath(raw: ByteArray): String?
    @JvmStatic private external fun nativeWaveformPeaks(samples: ShortArray, channels: Int, buckets: Int): FloatArray?
    @JvmStatic private external fun nativeDetectBeatsMs(samples: ShortArray, sampleRate: Int, channels: Int): IntArray?
}
