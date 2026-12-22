pub fn sanitize_zip_entry(raw: &str) -> Option<String> {
    if raw.is_empty() || raw.contains('\0') {
        return None;
    }
    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') {
        return None;
    }
    let bytes = normalized.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return None;
    }
    let mut parts = Vec::new();
    for part in normalized.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || part.starts_with('.') {
            return None;
        }
        parts.push(part);
    }
    if parts.is_empty() {
        return None;
    }
    Some(parts.join("/"))
}

pub fn extract_alight_share_path(raw: &str) -> Option<String> {
    let marker = "/am/share/u/";
    let idx = raw.find(marker)?;
    let after_u = &raw[idx + marker.len()..];
    let p_marker = "/p/";
    let p_idx = after_u.find(p_marker)?;
    let uid = &after_u[..p_idx];
    if !valid_share_token(uid) {
        return None;
    }
    let after_p = &after_u[p_idx + p_marker.len()..];
    let end = after_p
        .bytes()
        .position(|b| !(b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
        .unwrap_or(after_p.len());
    let pid = &after_p[..end];
    if !valid_share_token(pid) {
        return None;
    }
    Some(format!("share/u/{}/p/{}", uid, pid))
}

fn valid_share_token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
