pub mod audio_dsp;
pub mod ffi;
pub mod importer;
pub mod migration;
pub mod xml;

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use crate::audio_dsp::{detect_beats_ms, waveform_peaks};
    use crate::importer::{extract_alight_share_path, sanitize_zip_entry};
    use crate::migration::normalize_alight_scene;
    use crate::xml::{parse_xml, XmlNode};

    fn decode_binary(buf: &[u8]) -> XmlNode {
        fn read_u32(buf: &[u8], pos: &mut usize) -> u32 {
            let v = u32::from_le_bytes(buf[*pos..*pos + 4].try_into().unwrap());
            *pos += 4;
            v
        }
        fn read_str(buf: &[u8], pos: &mut usize) -> String {
            let len = read_u32(buf, pos) as usize;
            let s = std::str::from_utf8(&buf[*pos..*pos + len]).unwrap().to_string();
            *pos += len;
            s
        }
        fn read_node(buf: &[u8], pos: &mut usize) -> XmlNode {
            let name = read_str(buf, pos);
            let attr_count = read_u32(buf, pos) as usize;
            let mut attrs = Vec::with_capacity(attr_count);
            for _ in 0..attr_count {
                attrs.push((read_str(buf, pos), read_str(buf, pos)));
            }
            let text = read_str(buf, pos);
            let child_count = read_u32(buf, pos) as usize;
            let mut children = Vec::with_capacity(child_count);
            for _ in 0..child_count {
                children.push(read_node(buf, pos));
            }
            XmlNode {
                name,
                attrs,
                children,
                text,
            }
        }
        let mut pos = 0;
        let node = read_node(buf, &mut pos);
        assert_eq!(pos, buf.len());
        node
    }

    #[test]
    fn parses_entities_cdata_and_content_whitespace() {
        let raw = "\u{FEFF}<?xml version='1.0' encoding='UTF-8'?>\n\
            <!-- comment -->\n\
            <scene title=\"A &amp; B &lt;1&gt; &#65; &#x42;\">\n\
              <text id=\"1\">\n\
                <content>  hello  \nworld  </content>\n\
              </text>\n\
              <shape id=\"2\" label='ok'><![CDATA[raw<tag>]]></shape>\n\
            </scene>";
        let parsed = parse_xml(raw, 1000).unwrap();
        assert_eq!(parsed.attr("title"), Some("A & B <1> A B"));
        assert_eq!(parsed.children[0].children[0].text, "  hello  \nworld  ");
        assert_eq!(parsed.children[1].text, "raw<tag>");
        let bin = parsed.encode_binary();
        assert_eq!(decode_binary(&bin), parsed);
    }

    #[test]
    fn enforces_depth_and_node_limits() {
        let raw = "<scene><shape/><shape/></scene>";
        assert!(parse_xml(raw, 2).is_err());
        let mut deep = String::new();
        for _ in 0..260 {
            deep.push_str("<a>");
        }
        for _ in 0..260 {
            deep.push_str("</a>");
        }
        assert!(parse_xml(&deep, 1000).is_err());
    }

    #[test]
    fn normalizes_alight_scene_structure() {
        let raw = "<scene am=\"com.alightcreative.motion\">\
            <shape id=\"1\" blending=\"multiply\">\
              <transform><opacity value=\"0.5\"/></transform>\
            </shape>\
            <shape id=\"2\" blending=\"add\"/>\
            <text id=\"3\"><content>hi</content></text>\
            <embedScene id=\"4\" startTime=\"0\" endTime=\"4000\" inTime=\"0\">\
              <scene totalTime=\"2000\"/>\
            </embedScene>\
        </scene>";
        let mut node = parse_xml(raw, 1000).unwrap();
        assert!(normalize_alight_scene(&mut node));
        assert_eq!(node.attr("am"), Some("app.absentmotion"));
        assert_eq!(node.attr("alightImport"), Some("true"));
        assert_eq!(
            node.children[0].children[0].children[0].attr("value"),
            Some("0.25")
        );
        assert_eq!(node.children[1].attr("blending"), Some("linear-dodge"));
        assert_eq!(node.children[2].attr("textMetrics"), Some("pixel"));
        assert_eq!(node.children[3].children[0].attr("retime"), Some("freeze"));
    }

    #[test]
    fn parses_real_downloads_xml_if_present() {
        let dir = Path::new(r"C:\Users\stock\Downloads");
        if !dir.is_dir() {
            return;
        }
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()).map(|s| s.eq_ignore_ascii_case("xml")) != Some(true) {
                continue;
            }
            let raw = fs::read_to_string(&path).unwrap();
            let node = parse_xml(&raw, 500_000).unwrap_or_else(|e| panic!("{:?}: {}", path, e));
            assert_eq!(node.name, "scene");
            let bin = node.encode_binary();
            assert_eq!(decode_binary(&bin), node);
            assert!(!node.to_xml().is_empty());
        }
    }

    #[test]
    fn sanitizes_zip_and_extracts_share_path() {
        assert_eq!(sanitize_zip_entry("media/photo.png"), Some("media/photo.png".to_string()));
        assert_eq!(sanitize_zip_entry("../evil.xml"), None);
        assert_eq!(sanitize_zip_entry("/etc/passwd"), None);
        assert_eq!(sanitize_zip_entry("C:\\Windows\\cmd.exe"), None);
        assert_eq!(sanitize_zip_entry("a\0b.png"), None);
        assert_eq!(sanitize_zip_entry(".hidden/file.png"), None);
        assert_eq!(
            extract_alight_share_path("https://alightcreative.com/am/share/u/abc_123/p/xyz-789?foo=1"),
            Some("share/u/abc_123/p/xyz-789".to_string())
        );
        assert_eq!(extract_alight_share_path("https://example.com/nope"), None);
    }

    #[test]
    fn computes_waveform_and_detects_beats() {
        let sr = 16_000u32;
        let mut samples = vec![0i16; sr as usize * 3];
        for beat_sec in [0.5f32, 1.0, 1.5, 2.0] {
            let start = (beat_sec * sr as f32) as usize;
            for i in 0..800 {
                let s = (i as f32 * 0.25).sin() * 28_000.0;
                samples[start + i] = s as i16;
            }
        }
        let peaks = waveform_peaks(&samples, 1, 12);
        assert_eq!(peaks.len(), 12);
        assert!(peaks.iter().any(|&p| p > 0.7));
        let beats = detect_beats_ms(&samples, sr, 1);
        assert!(beats.len() >= 3, "detected beats: {:?}", beats);
    }
}
