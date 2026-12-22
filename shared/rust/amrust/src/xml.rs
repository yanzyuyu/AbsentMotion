use std::fmt::Write;

const MAX_DEPTH: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XmlNode {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<XmlNode>,
    pub text: String,
}

impl XmlNode {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attrs: Vec::new(),
            children: Vec::new(),
            text: String::new(),
        }
    }

    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    pub fn set_attr(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key_s = key.into();
        let val_s = value.into();
        if let Some((_, existing)) = self.attrs.iter_mut().find(|(k, _)| *k == key_s) {
            *existing = val_s;
        } else {
            self.attrs.push((key_s, val_s));
        }
    }

    pub fn to_xml(&self) -> String {
        let mut out = String::from("<?xml version='1.0' encoding='UTF-8' ?>\n");
        self.write_to(&mut out, 0);
        out
    }

    fn write_to(&self, out: &mut String, depth: usize) {
        for _ in 0..depth {
            out.push_str("  ");
        }
        out.push('<');
        out.push_str(&self.name);
        for (k, v) in &self.attrs {
            out.push(' ');
            out.push_str(k);
            out.push_str("=\"");
            escape_xml(out, v);
            out.push('"');
        }
        if self.children.is_empty() && self.text.is_empty() {
            out.push_str(" />\n");
            return;
        }
        out.push('>');
        if self.children.is_empty() {
            escape_xml(out, &self.text);
        } else {
            out.push('\n');
            for child in &self.children {
                child.write_to(out, depth + 1);
            }
            for _ in 0..depth {
                out.push_str("  ");
            }
        }
        let _ = write!(out, "</{}>\n", self.name);
    }

    pub fn encode_binary(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.encode_into(&mut out);
        out
    }

    fn encode_into(&self, out: &mut Vec<u8>) {
        write_str(out, &self.name);
        out.extend_from_slice(&(self.attrs.len() as u32).to_le_bytes());
        for (k, v) in &self.attrs {
            write_str(out, k);
            write_str(out, v);
        }
        write_str(out, &self.text);
        out.extend_from_slice(&(self.children.len() as u32).to_le_bytes());
        for child in &self.children {
            child.encode_into(out);
        }
    }
}

fn write_str(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
}

fn escape_xml(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            '\t' => out.push_str("&#9;"),
            c if c >= ' ' && c != '\u{FFFE}' && c != '\u{FFFF}' => out.push(c),
            _ => {}
        }
    }
}

pub fn parse_xml(input: &str, max_nodes: usize) -> Result<XmlNode, String> {
    let cleaned = input.strip_prefix('\u{FEFF}').unwrap_or(input);
    let mut parser = Parser {
        bytes: cleaned.as_bytes(),
        pos: 0,
        remaining: max_nodes,
    };
    parser.parse_document()
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    remaining: usize,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        unsafe { std::str::from_utf8_unchecked(&self.bytes[self.pos..]) }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn starts_with(&self, needle: &[u8]) -> bool {
        self.bytes[self.pos..].starts_with(needle)
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if b == b' ' || b == b'\t' || b == b'\r' || b == b'\n' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn skip_pi(&mut self) -> Result<(), String> {
        self.pos += 2;
        if let Some(rel) = self.find_bytes(b"?>") {
            self.pos += rel + 2;
            Ok(())
        } else {
            Err("unterminated processing instruction".to_string())
        }
    }

    fn skip_comment(&mut self) -> Result<(), String> {
        self.pos += 4;
        if let Some(rel) = self.find_bytes(b"-->") {
            self.pos += rel + 3;
            Ok(())
        } else {
            Err("unterminated comment".to_string())
        }
    }

    fn skip_doctype(&mut self) -> Result<(), String> {
        self.pos += 2;
        let mut depth = 1usize;
        while self.pos < self.bytes.len() && depth > 0 {
            let b = self.bytes[self.pos];
            if b == b'<' {
                depth += 1;
            } else if b == b'>' {
                depth -= 1;
            }
            self.pos += 1;
        }
        if depth == 0 {
            Ok(())
        } else {
            Err("unterminated doctype".to_string())
        }
    }

    fn find_bytes(&self, needle: &[u8]) -> Option<usize> {
        let hay = &self.bytes[self.pos..];
        if needle.is_empty() || hay.len() < needle.len() {
            return None;
        }
        hay.windows(needle.len()).position(|w| w == needle)
    }

    fn parse_name(&mut self) -> Result<String, String> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b == b' '
                || b == b'\t'
                || b == b'\r'
                || b == b'\n'
                || b == b'>'
                || b == b'/'
                || b == b'='
                || b == b'<'
            {
                break;
            }
            self.pos += 1;
        }
        if self.pos == start {
            return Err(format!("expected tag or attribute name at byte {}", start));
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .map(|s| s.to_string())
            .map_err(|_| "invalid utf-8 in name".to_string())
    }

    fn parse_attr_value(&mut self) -> Result<String, String> {
        self.skip_ws();
        let quote = match self.peek() {
            Some(b'"') | Some(b'\'') => self.bytes[self.pos],
            _ => return Err(format!("expected quote at byte {}", self.pos)),
        };
        self.pos += 1;
        let start = self.pos;
        let mut out = String::new();
        let mut seg_start = start;
        while let Some(b) = self.peek() {
            if b == quote {
                if seg_start < self.pos {
                    out.push_str(&self.slice_utf8(seg_start, self.pos)?);
                }
                self.pos += 1;
                return Ok(out);
            }
            if b == b'&' {
                if seg_start < self.pos {
                    out.push_str(&self.slice_utf8(seg_start, self.pos)?);
                }
                self.decode_entity(&mut out)?;
                seg_start = self.pos;
            } else {
                self.pos += 1;
            }
        }
        Err("unterminated attribute value".to_string())
    }

    fn slice_utf8(&self, start: usize, end: usize) -> Result<&'a str, String> {
        std::str::from_utf8(&self.bytes[start..end]).map_err(|_| "invalid utf-8".to_string())
    }

    fn decode_entity(&mut self, out: &mut String) -> Result<(), String> {
        self.pos += 1;
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b == b';' {
                let ent = self.slice_utf8(start, self.pos)?;
                self.pos += 1;
                match ent {
                    "amp" => out.push('&'),
                    "lt" => out.push('<'),
                    "gt" => out.push('>'),
                    "quot" => out.push('"'),
                    "apos" => out.push('\''),
                    s if s.starts_with("#x") || s.starts_with("#X") => {
                        let code = u32::from_str_radix(&s[2..], 16)
                            .map_err(|_| format!("invalid entity &{};", s))?;
                        let ch = char::from_u32(code)
                            .ok_or_else(|| format!("invalid char code &{};", s))?;
                        out.push(ch);
                    }
                    s if s.starts_with('#') => {
                        let code = s[1..]
                            .parse::<u32>()
                            .map_err(|_| format!("invalid entity &{};", s))?;
                        let ch = char::from_u32(code)
                            .ok_or_else(|| format!("invalid char code &{};", s))?;
                        out.push(ch);
                    }
                    s => return Err(format!("unknown entity &{};", s)),
                }
                return Ok(());
            }
            if b == b'<' || b == b'&' {
                break;
            }
            self.pos += 1;
        }
        Err(format!("unterminated entity at byte {}", start))
    }

    fn parse_document(&mut self) -> Result<XmlNode, String> {
        loop {
            self.skip_ws();
            if self.pos >= self.bytes.len() {
                return Err("empty xml document".to_string());
            }
            if self.starts_with(b"<?") {
                self.skip_pi()?;
            } else if self.starts_with(b"<!--") {
                self.skip_comment()?;
            } else if self.starts_with(b"<!") {
                self.skip_doctype()?;
            } else if self.peek() == Some(b'<') {
                return self.parse_element(1);
            } else {
                return Err(format!("unexpected content at byte {}", self.pos));
            }
        }
    }

    fn parse_element(&mut self, depth: usize) -> Result<XmlNode, String> {
        if depth > MAX_DEPTH {
            return Err(format!("xml exceeds max depth {}", MAX_DEPTH));
        }
        if self.remaining == 0 {
            return Err("xml exceeds max node budget".to_string());
        }
        self.remaining -= 1;
        self.pos += 1;
        let name = self.parse_name()?;
        let mut attrs = Vec::new();
        let mut self_closing = false;

        loop {
            self.skip_ws();
            match self.peek() {
                Some(b'/') => {
                    if self.starts_with(b"/>") {
                        self.pos += 2;
                        self_closing = true;
                        break;
                    }
                    return Err(format!("unexpected '/' at byte {}", self.pos));
                }
                Some(b'>') => {
                    self.pos += 1;
                    break;
                }
                Some(_) => {
                    let key = self.parse_name()?;
                    self.skip_ws();
                    if self.peek() != Some(b'=') {
                        return Err(format!("expected '=' after attribute {}", key));
                    }
                    self.pos += 1;
                    let val = self.parse_attr_value()?;
                    if let Some((_, existing)) = attrs.iter_mut().find(|(k, _)| *k == key) {
                        *existing = val;
                    } else {
                        attrs.push((key, val));
                    }
                }
                None => return Err(format!("unclosed start tag <{}>", name)),
            }
        }

        if self_closing {
            return Ok(XmlNode {
                name,
                attrs,
                children: Vec::new(),
                text: String::new(),
            });
        }

        let mut children = Vec::new();
        let mut text = String::new();

        loop {
            if self.pos >= self.bytes.len() {
                return Err(format!("unexpected end of xml in <{}>", name));
            }
            if self.peek() == Some(b'<') {
                if self.starts_with(b"</") {
                    self.pos += 2;
                    let end_name = self.parse_name()?;
                    self.skip_ws();
                    if self.peek() != Some(b'>') {
                        return Err(format!("expected '>' in closing tag </{}>", end_name));
                    }
                    self.pos += 1;
                    if end_name != name {
                        return Err(format!("mismatched closing tag </{}> for <{}>", end_name, name));
                    }
                    break;
                } else if self.starts_with(b"<!--") {
                    self.skip_comment()?;
                } else if self.starts_with(b"<![CDATA[") {
                    self.pos += 9;
                    let rel = self.find_bytes(b"]]>").ok_or_else(|| "unterminated cdata".to_string())?;
                    let chunk = self.slice_utf8(self.pos, self.pos + rel)?;
                    text.push_str(chunk);
                    self.pos += rel + 3;
                } else if self.starts_with(b"<?") {
                    self.skip_pi()?;
                } else {
                    children.push(self.parse_element(depth + 1)?);
                }
            } else {
                let mut chunk = String::new();
                let mut seg_start = self.pos;
                while let Some(b) = self.peek() {
                    if b == b'<' {
                        break;
                    }
                    if b == b'&' {
                        if seg_start < self.pos {
                            chunk.push_str(self.slice_utf8(seg_start, self.pos)?);
                        }
                        self.decode_entity(&mut chunk)?;
                        seg_start = self.pos;
                    } else {
                        self.pos += 1;
                    }
                }
                if seg_start < self.pos {
                    chunk.push_str(self.slice_utf8(seg_start, self.pos)?);
                }
                if !chunk.is_empty()
                    && (name == "content"
                        || !(chunk.trim().is_empty()
                            && (chunk.contains('\n') || chunk.contains('\t'))))
                {
                    text.push_str(&chunk);
                }
            }
        }

        let final_text = if children.is_empty() { text } else { String::new() };
        let _ = self.rest();
        Ok(XmlNode {
            name,
            attrs,
            children,
            text: final_text,
        })
    }
}
