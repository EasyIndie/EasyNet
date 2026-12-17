use crate::inventory::InventoryError;

use super::InventoryError::Invalid;

/// Strictly validates JSON before serde decoding: UTF-8, no duplicate object
/// keys (including escaped duplicates), JSON integers fitting in i64 only, and
/// no trailing data. Mirrors the Go controller's token scanner.
pub(crate) fn validate_strict_json(data: &[u8]) -> Result<(), InventoryError> {
    if std::str::from_utf8(data).is_err() {
        return Err(Invalid);
    }
    let mut parser = Parser {
        bytes: data,
        index: 0,
    };
    parser.skip_ws();
    parser.value(0)?;
    parser.skip_ws();
    if parser.index != data.len() {
        return Err(Invalid);
    }
    Ok(())
}

struct Parser<'a> {
    bytes: &'a [u8],
    index: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.index).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.index += 1;
        }
    }

    fn expect(&mut self, byte: u8) -> Result<(), InventoryError> {
        if self.peek() == Some(byte) {
            self.index += 1;
            Ok(())
        } else {
            Err(Invalid)
        }
    }

    fn value(&mut self, depth: usize) -> Result<(), InventoryError> {
        if depth > 64 {
            return Err(Invalid);
        }
        match self.peek().ok_or(Invalid)? {
            b'{' => self.object(depth + 1),
            b'[' => self.array(depth + 1),
            b'"' => {
                self.string()?;
                Ok(())
            }
            b't' => self.literal(b"true"),
            b'f' => self.literal(b"false"),
            b'n' => self.literal(b"null"),
            b'-' | b'0'..=b'9' => self.number(),
            _ => Err(Invalid),
        }
    }

    fn literal(&mut self, literal: &[u8]) -> Result<(), InventoryError> {
        if self.bytes[self.index..].starts_with(literal) {
            self.index += literal.len();
            Ok(())
        } else {
            Err(Invalid)
        }
    }

    fn object(&mut self, depth: usize) -> Result<(), InventoryError> {
        self.expect(b'{')?;
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.index += 1;
            return Ok(());
        }
        let mut seen = std::collections::HashSet::new();
        loop {
            if self.peek() != Some(b'"') {
                return Err(Invalid);
            }
            let key = self.string()?;
            if !seen.insert(key) {
                return Err(Invalid);
            }
            self.skip_ws();
            self.expect(b':')?;
            self.skip_ws();
            self.value(depth)?;
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.index += 1;
                    self.skip_ws();
                }
                Some(b'}') => {
                    self.index += 1;
                    return Ok(());
                }
                _ => return Err(Invalid),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<(), InventoryError> {
        self.expect(b'[')?;
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.index += 1;
            return Ok(());
        }
        loop {
            self.value(depth)?;
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.index += 1;
                    self.skip_ws();
                }
                Some(b']') => {
                    self.index += 1;
                    return Ok(());
                }
                _ => return Err(Invalid),
            }
        }
    }

    fn string(&mut self) -> Result<String, InventoryError> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            let byte = self.peek().ok_or(Invalid)?;
            match byte {
                b'"' => {
                    self.index += 1;
                    return Ok(out);
                }
                0x00..=0x1f => return Err(Invalid),
                b'\\' => {
                    self.index += 1;
                    let escaped = self.peek().ok_or(Invalid)?;
                    self.index += 1;
                    match escaped {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let unit = self.hex4()?;
                            if (0xD800..=0xDBFF).contains(&unit) {
                                if self.peek() != Some(b'\\') {
                                    return Err(Invalid);
                                }
                                self.index += 1;
                                if self.peek() != Some(b'u') {
                                    return Err(Invalid);
                                }
                                self.index += 1;
                                let low = self.hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(Invalid);
                                }
                                let code = 0x10000
                                    + (((unit as u32) - 0xD800) << 10)
                                    + ((low as u32) - 0xDC00);
                                out.push(char::from_u32(code).ok_or(Invalid)?);
                            } else if (0xDC00..=0xDFFF).contains(&unit) {
                                return Err(Invalid);
                            } else {
                                out.push(char::from_u32(unit as u32).ok_or(Invalid)?);
                            }
                        }
                        _ => return Err(Invalid),
                    }
                }
                _ => {
                    let s = std::str::from_utf8(&self.bytes[self.index..]).map_err(|_| Invalid)?;
                    let ch = s.chars().next().ok_or(Invalid)?;
                    out.push(ch);
                    self.index += ch.len_utf8();
                }
            }
        }
    }

    fn hex4(&mut self) -> Result<u16, InventoryError> {
        let mut value = 0u16;
        for _ in 0..4 {
            let byte = self.peek().ok_or(Invalid)?;
            self.index += 1;
            let digit = match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => return Err(Invalid),
            };
            value = (value << 4) | digit as u16;
        }
        Ok(value)
    }

    fn number(&mut self) -> Result<(), InventoryError> {
        let start = self.index;
        if self.peek() == Some(b'-') {
            self.index += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.index += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(Invalid);
                }
            }
            Some(b'1'..=b'9') => {
                self.index += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.index += 1;
                }
            }
            _ => return Err(Invalid),
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            // The Go scanner requires every JSON number to be an int64.
            return Err(Invalid);
        }
        let text = std::str::from_utf8(&self.bytes[start..self.index]).map_err(|_| Invalid)?;
        text.parse::<i64>().map_err(|_| Invalid)?;
        Ok(())
    }
}
