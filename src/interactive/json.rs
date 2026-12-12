//! A small JSON reader for completion manifests.
//!
//! It works on bytes, so it never builds a `String`. Strings keep their
//! UTF-8 bytes as written, and `\uXXXX` escapes are encoded to UTF-8.
//! Escapes that name a surrogate are rejected.

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Json {
    Null,
    Bool(bool),
    Number,
    Str(Vec<u8>),
    Array(Vec<Json>),
    Object(Vec<(Vec<u8>, Json)>),
}

impl Json {
    /// The value under `key`, when this is an object.
    pub(crate) fn get(&self, key: &[u8]) -> Option<&Json> {
        match self {
            Json::Object(fields) => fields
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub(crate) fn as_str(&self) -> Option<&[u8]> {
        match self {
            Json::Str(text) => Some(text),
            _ => None,
        }
    }

    pub(crate) fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }
}

/// Reads one JSON document. Text after the document is an error.
pub(crate) fn parse(text: &[u8]) -> Result<Json, &'static str> {
    let mut parser = Parser {
        bytes: text,
        pos: 0,
    };
    let value = parser.value()?;
    parser.skip_space();
    if parser.pos != text.len() {
        return Err("unexpected text after the document");
    }
    Ok(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.pos += 1;
        Some(byte)
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn expect(&mut self, want: u8) -> Result<(), &'static str> {
        match self.next() {
            Some(byte) if byte == want => Ok(()),
            _ => Err("unexpected character"),
        }
    }

    fn value(&mut self) -> Result<Json, &'static str> {
        self.skip_space();
        match self.peek() {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => self.string().map(Json::Str),
            Some(b't') => self.literal(b"true", Json::Bool(true)),
            Some(b'f') => self.literal(b"false", Json::Bool(false)),
            Some(b'n') => self.literal(b"null", Json::Null),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => Err("unexpected character"),
        }
    }

    fn literal(&mut self, word: &[u8], value: Json) -> Result<Json, &'static str> {
        for &want in word {
            self.expect(want)?;
        }
        Ok(value)
    }

    fn number(&mut self) -> Result<Json, &'static str> {
        let start = self.pos;
        while matches!(
            self.peek(),
            Some(b'0'..=b'9' | b'+' | b'-' | b'.' | b'e' | b'E')
        ) {
            self.pos += 1;
        }
        if !self.bytes[start..self.pos].iter().any(u8::is_ascii_digit) {
            return Err("bad number");
        }
        Ok(Json::Number)
    }

    fn string(&mut self) -> Result<Vec<u8>, &'static str> {
        self.expect(b'"')?;
        let mut out = Vec::new();
        loop {
            match self.next() {
                None => return Err("unterminated string"),
                Some(b'"') => return Ok(out),
                Some(b'\\') => self.escape(&mut out)?,
                Some(byte) => out.push(byte),
            }
        }
    }

    fn escape(&mut self, out: &mut Vec<u8>) -> Result<(), &'static str> {
        let byte = match self.next() {
            Some(b'"') => b'"',
            Some(b'\\') => b'\\',
            Some(b'/') => b'/',
            Some(b'b') => 0x08,
            Some(b'f') => 0x0c,
            Some(b'n') => b'\n',
            Some(b'r') => b'\r',
            Some(b't') => b'\t',
            Some(b'u') => {
                let mut code = 0u32;
                for _ in 0..4 {
                    let digit = self
                        .next()
                        .and_then(|byte| (byte as char).to_digit(16))
                        .ok_or("bad \\u escape")?;
                    code = code * 16 + digit;
                }
                let ch = char::from_u32(code).ok_or("bad \\u escape")?;
                let mut utf8 = [0u8; 4];
                out.extend_from_slice(ch.encode_utf8(&mut utf8).as_bytes());
                return Ok(());
            }
            _ => return Err("bad escape"),
        };
        out.push(byte);
        Ok(())
    }

    fn array(&mut self) -> Result<Json, &'static str> {
        self.expect(b'[')?;
        let mut items = Vec::new();
        self.skip_space();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_space();
            match self.next() {
                Some(b',') => {}
                Some(b']') => return Ok(Json::Array(items)),
                _ => return Err("expected ',' or ']'"),
            }
        }
    }

    fn object(&mut self) -> Result<Json, &'static str> {
        self.expect(b'{')?;
        let mut fields = Vec::new();
        self.skip_space();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Object(fields));
        }
        loop {
            self.skip_space();
            let key = self.string()?;
            self.skip_space();
            self.expect(b':')?;
            let value = self.value()?;
            fields.push((key, value));
            self.skip_space();
            match self.next() {
                Some(b',') => {}
                Some(b'}') => return Ok(Json::Object(fields)),
                _ => return Err("expected ',' or '}'"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_objects_arrays_and_escapes() {
        let value = parse(br#" {"a": [1, -2.5e3, true, null], "b": "x\n\"\u0041"} "#).unwrap();
        assert_eq!(
            value.get(b"a").and_then(Json::as_array).map(<[Json]>::len),
            Some(4)
        );
        assert_eq!(value.get(b"b").and_then(Json::as_str), Some(&b"x\n\"A"[..]));
        assert_eq!(value.get(b"missing"), None);
    }

    #[test]
    fn unicode_escapes_become_utf8() {
        let value = parse(br#""\u00e9""#).unwrap();
        assert_eq!(value.as_str(), Some("\u{e9}".as_bytes()));
    }

    #[test]
    fn rejects_malformed_documents() {
        assert!(parse(b"{\"a\": }").is_err());
        assert!(parse(b"[1, 2").is_err());
        assert!(parse(b"\"open").is_err());
        assert!(parse(b"{} trailing").is_err());
        assert!(parse(b"\"\\q\"").is_err());
        assert!(parse(b"\"\\ud800\"").is_err());
        assert!(parse(b"-").is_err());
    }
}
