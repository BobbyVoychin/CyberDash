// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! A small, strict JSON reader for replies from the internet. Limits depth, refuses anything malformed.

#[derive(Clone, PartialEq, Debug)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

const DEEPEST: usize = 12;

impl Json {
    pub fn parse(text: &str) -> Option<Json> {
        let mut r = Reader { b: text.as_bytes(), text, i: 0 };
        let v = r.value(0)?;
        r.space();
        (r.i == r.b.len()).then_some(v)
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(all) => all.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn list(&self) -> &[Json] {
        if let Json::List(l) = self { l } else { &[] }
    }
    pub fn number(&self) -> Option<f64> {
        if let Json::Number(n) = self { Some(*n) } else { None }
    }
    pub fn text(&self) -> Option<&str> {
        if let Json::Text(t) = self { Some(t) } else { None }
    }
}

struct Reader<'a> {
    b: &'a [u8],
    text: &'a str,
    i: usize,
}

impl Reader<'_> {
    fn space(&mut self) {
        while matches!(self.b.get(self.i), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.i += 1;
        }
    }

    fn take(&mut self, c: u8) -> Option<()> {
        self.space();
        (self.b.get(self.i) == Some(&c)).then(|| self.i += 1)
    }

    fn word(&mut self, w: &str, v: Json) -> Option<Json> {
        self.b[self.i..].starts_with(w.as_bytes()).then(|| {
            self.i += w.len();
            v
        })
    }

    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > DEEPEST {
            return None;
        }
        self.space();
        match self.b.get(self.i)? {
            b'n' => self.word("null", Json::Null),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'"' => self.string().map(Json::Text),
            b'[' => {
                self.i += 1;
                let mut all = Vec::new();
                if self.take(b']').is_some() {
                    return Some(Json::List(all));
                }
                loop {
                    all.push(self.value(depth + 1)?);
                    if self.take(b',').is_none() {
                        self.take(b']')?;
                        return Some(Json::List(all));
                    }
                }
            }
            b'{' => {
                self.i += 1;
                let mut all = Vec::new();
                if self.take(b'}').is_some() {
                    return Some(Json::Object(all));
                }
                loop {
                    self.space();
                    let key = self.string()?;
                    self.take(b':')?;
                    all.push((key, self.value(depth + 1)?));
                    if self.take(b',').is_none() {
                        self.take(b'}')?;
                        return Some(Json::Object(all));
                    }
                }
            }
            b'-' | b'0'..=b'9' => {
                let start = self.i;
                while matches!(self.b.get(self.i), Some(b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')) {
                    self.i += 1;
                }
                let n: f64 = self.text[start..self.i].parse().ok()?;
                n.is_finite().then_some(Json::Number(n))
            }
            _ => None,
        }
    }

    fn string(&mut self) -> Option<String> {
        if self.b.get(self.i) != Some(&b'"') {
            return None;
        }
        self.i += 1;
        let mut out = String::new();
        loop {
            let c = self.text[self.i..].chars().next()?;
            self.i += c.len_utf8();
            match c {
                '"' => return Some(out),
                '\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    out.push(match e {
                        b'"' | b'\\' | b'/' => e as char,
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' | b'f' => ' ',
                        b'u' => self.escaped()?,
                        _ => return None,
                    });
                }
                c if (c as u32) < 0x20 => return None,
                c => out.push(c),
            }
        }
    }

    fn hex(&mut self) -> Option<u32> {
        let part = self.b.get(self.i..self.i + 4)?;
        if !part.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        self.i += 4;
        u32::from_str_radix(std::str::from_utf8(part).ok()?, 16).ok()
    }

    fn escaped(&mut self) -> Option<char> {
        let a = self.hex()?;
        if !(0xd800..0xdc00).contains(&a) {
            return char::from_u32(a);
        }
        if self.b.get(self.i..self.i + 2)? != b"\\u" {
            return None;
        }
        self.i += 2;
        let b = self.hex()?.checked_sub(0xdc00).filter(|b| *b < 0x400)?;
        char::from_u32(0x10000 + (a - 0xd800) * 0x400 + b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_weather_service_sends() {
        let j = Json::parse(r#"{"a":{"t":[1,-2.5,3e1]},"n":"S\u00f3fia \ud83c\udf27","ok":true,"x":null}"#).unwrap();
        assert_eq!(j.get("a").unwrap().get("t").unwrap().list()[1].number(), Some(-2.5));
        assert_eq!(j.get("n").unwrap().text(), Some("Sófia 🌧"));
        assert_eq!(j.get("x"), Some(&Json::Null));
    }

    #[test]
    fn refuses_bad_text_without_crashing() {
        for bad in ["", "{", "[1,", "[1 2]", "{\"a\" 1}", "\"\\u12\"", "\"\\ud800x\"", "1e999", "nul", "[1]x", "\"\\", "{\"é", "--1", "\"a\nb\""] {
            assert_eq!(Json::parse(bad), None, "{bad}");
        }
        assert_eq!(Json::parse(&"[".repeat(100_000)), None);
    }
}
