use crate::xml::XmlNode;

const LAYER_TAGS: &[&str] = &[
    "shape",
    "text",
    "image",
    "video",
    "audio",
    "nullobj",
    "embedScene",
    "camera",
    "light",
    "drawing",
    "model",
];

fn is_layer_tag(name: &str) -> bool {
    LAYER_TAGS.contains(&name)
}

fn format_float(v: f32) -> String {
    if !v.is_finite() || v == 0.0 {
        return "0".to_string();
    }
    let s = format!("{:.6}", v);
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-0" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

fn finite_float(raw: &str) -> Option<f32> {
    raw.trim().parse::<f32>().ok().filter(|v| v.is_finite())
}

fn blend_alias(name: &str) -> Option<&'static str> {
    match name {
        "difference" => Some("diff"),
        "add" => Some("linear-dodge"),
        "luminosity" => Some("luminance"),
        _ => None,
    }
}

pub fn normalize_alight_scene(root: &mut XmlNode) -> bool {
    let mut changed = apply_blend_aliases(root);
    let foreign = root
        .attr("am")
        .map(|s| s.starts_with("com.alightcreative"))
        .unwrap_or(false);
    if foreign {
        root.set_attr("am", "app.absentmotion");
        root.set_attr("alightImport", "true");
        for child in &mut root.children {
            squared_blend_opacity(child);
            premul_blend(child);
            pixel_text(child);
            alight_strokes(child);
            held_group(child);
        }
        changed = true;
    }
    changed
}

fn apply_blend_aliases(node: &mut XmlNode) -> bool {
    let mut changed = false;
    if is_layer_tag(&node.name) {
        if let Some(next) = node.attr("blending").and_then(blend_alias) {
            node.set_attr("blending", next);
            changed = true;
        }
    }
    for child in &mut node.children {
        if apply_blend_aliases(child) {
            changed = true;
        }
    }
    changed
}

fn pixel_text(node: &mut XmlNode) {
    if node.name == "text" {
        node.set_attr("textMetrics", "pixel");
        return;
    }
    for child in &mut node.children {
        pixel_text(child);
    }
}

fn alight_strokes(node: &mut XmlNode) {
    if node.name == "drawing" {
        node.set_attr("strokeLook", "alight");
        return;
    }
    for child in &mut node.children {
        alight_strokes(child);
    }
}

fn premul_blend(node: &mut XmlNode) {
    if !is_layer_tag(&node.name) {
        return;
    }
    if node.name == "embedScene" {
        for child in &mut node.children {
            if child.name == "scene" {
                for grand in &mut child.children {
                    premul_blend(grand);
                }
            }
        }
    }
    let has_effect = node.children.iter().any(|c| c.name == "effect");
    if !has_effect && matches!(node.attr("blending"), Some("hard-light" | "soft-light")) {
        node.set_attr("blendSource", "premul");
    }
}

fn squared_blend_opacity(node: &mut XmlNode) {
    if !is_layer_tag(&node.name) {
        return;
    }
    if node.name == "embedScene" {
        for child in &mut node.children {
            if child.name == "scene" {
                for grand in &mut child.children {
                    squared_blend_opacity(grand);
                }
            }
        }
    }
    let has_effect = node.children.iter().any(|c| c.name == "effect");
    let blend = node.attr("blending").unwrap_or("");
    let should_square = matches!(blend, "multiply" | "subtract")
        || (!has_effect && matches!(blend, "screen" | "lighten" | "darken"));
    if !should_square {
        return;
    }
    let has_lift = node.children.iter().any(|c| {
        c.name == "effect"
            && matches!(
                c.attr("id"),
                Some("com.alightcreative.effects.lift" | "absent.backdrop")
            )
    });
    if has_lift {
        return;
    }
    for child in &mut node.children {
        if child.name != "transform" {
            continue;
        }
        for prop in &mut child.children {
            if prop.name != "opacity" {
                continue;
            }
            if let Some(val) = prop.attr("value").and_then(finite_float) {
                prop.set_attr("value", format_float(val * val));
            }
            for kf in &mut prop.children {
                if kf.name == "kf" {
                    if let Some(v) = kf.attr("v").and_then(finite_float) {
                        kf.set_attr("v", format_float(v * v));
                    }
                }
            }
        }
    }
}

fn held_group(node: &mut XmlNode) {
    if node.name != "embedScene" {
        return;
    }
    let in_time = node
        .attr("inTime")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0)
        .max(0);
    let start_time = node
        .attr("startTime")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    let end_time = node
        .attr("endTime")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    let speed = node.attr("speed").and_then(finite_float).unwrap_or(1.0);
    let has_speed_map = node
        .children
        .iter()
        .any(|c| c.name == "speedMap" || c.name == "frame");
    let played = in_time + end_time - start_time;

    if let Some(inner) = node.children.iter_mut().find(|c| c.name == "scene") {
        let is_retime_off = inner.attr("retime").unwrap_or("off") == "off";
        let total = inner
            .attr("totalTime")
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(i64::MAX);
        for child in &mut inner.children {
            held_group(child);
        }
        if is_retime_off && speed == 1.0 && !has_speed_map && played > total {
            inner.set_attr("retime", "freeze");
        }
    }
}
