//! A strict JSON reader that keeps the place of every value in its source.
//! Bounded in depth and in number of values, whatever it is given.

/// Deep enough for any real settings file, shallow enough for the stack.
const DEPTH: usize = 64;
const VALUES: usize = 100_000;

/// A value and the bytes it takes in the source.
#[derive(Debug, PartialEq)]
pub struct Node {
    pub start: usize,
    pub end: usize,
    pub value: Value,
}
#[derive(Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number,
    Text(String),
    List(Vec<Node>),
    Map(Vec<Entry>),
}
/// A key, decoded, with the place of its opening quote.
#[derive(Debug, PartialEq)]
pub struct Entry {
    pub key: String,
    pub start: usize,
    pub node: Node,
}

impl Node {
    pub fn text(&self) -> Option<&str> {
        match &self.value {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }
    pub fn list(&self) -> Option<&[Node]> {
        match &self.value {
            Value::List(list) => Some(list),
            _ => None,
        }
    }
    pub fn map(&self) -> Option<&[Entry]> {
        match &self.value {
            Value::Map(map) => Some(map),
            _ => None,
        }
    }
    /// The last value under this key, as every JSON reader does.
    pub fn get(&self, key: &str) -> Option<&Node> {
        let entry = self.map()?.iter().rev().find(|e| e.key == key)?;
        Some(&entry.node)
    }
}

/// Reads one whole document. Comments, trailing commas and a byte order mark
/// are refused, like anything else the format does not allow.
pub fn parse(source: &str) -> Option<Node> {
    let mut reader = Reader {
        source,
        at: 0,
        values: 0,
    };
    reader.space();
    let node = reader.value(0)?;
    reader.space();
    (reader.at == source.len()).then_some(node)
}

/// A JSON string for this text, quotes included.
pub fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

struct Reader<'a> {
    source: &'a str,
    at: usize,
    values: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.source.as_bytes().get(self.at).copied()
    }
    fn take(&mut self, byte: u8) -> Option<()> {
        (self.peek()? == byte).then(|| self.at += 1)
    }
    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.at += 1
        }
    }
    fn word(&mut self, word: &str, value: Value) -> Option<Value> {
        self.source[self.at..].starts_with(word).then(|| {
            self.at += word.len();
            value
        })
    }
    fn value(&mut self, depth: usize) -> Option<Node> {
        self.values += 1;
        if depth > DEPTH || self.values > VALUES {
            return None;
        }
        let start = self.at;
        let value = match self.peek()? {
            b'n' => self.word("null", Value::Null)?,
            b't' => self.word("true", Value::Bool(true))?,
            b'f' => self.word("false", Value::Bool(false))?,
            b'"' => Value::Text(self.string()?),
            b'[' => {
                let mut list = Vec::new();
                self.items(b']', |reader| {
                    list.push(reader.value(depth + 1)?);
                    Some(())
                })?;
                Value::List(list)
            }
            b'{' => {
                let mut map = Vec::new();
                self.items(b'}', |reader| {
                    let start = reader.at;
                    let key = reader.string()?;
                    reader.space();
                    reader.take(b':')?;
                    reader.space();
                    let node = reader.value(depth + 1)?;
                    map.push(Entry { key, start, node });
                    Some(())
                })?;
                Value::Map(map)
            }
            _ => self.number()?,
        };
        Some(Node {
            start,
            end: self.at,
            value,
        })
    }
    /// What stands between two brackets, separated by commas.
    fn items(&mut self, close: u8, mut item: impl FnMut(&mut Self) -> Option<()>) -> Option<()> {
        self.at += 1;
        self.space();
        if self.take(close).is_some() {
            return Some(());
        }
        loop {
            item(self)?;
            self.space();
            if self.take(close).is_some() {
                return Some(());
            }
            self.take(b',')?;
            self.space();
        }
    }
    fn digits(&mut self) -> Option<()> {
        let from = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1
        }
        (self.at > from).then_some(())
    }
    fn number(&mut self) -> Option<Value> {
        let _ = self.take(b'-');
        if self.take(b'0').is_none() {
            self.digits()?
        }
        if self.take(b'.').is_some() {
            self.digits()?
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1
            }
            self.digits()?
        }
        Some(Value::Number)
    }
    fn string(&mut self) -> Option<String> {
        self.take(b'"')?;
        let mut out = String::new();
        loop {
            let from = self.at;
            while !matches!(self.peek()?, b'"' | b'\\' | 0..=0x1f) {
                self.at += 1
            }
            out.push_str(&self.source[from..self.at]);
            if self.take(b'"').is_some() {
                return Some(out);
            }
            self.take(b'\\')?;
            let escape = self.peek()?;
            self.at += 1;
            out.push(match escape {
                b'"' | b'\\' | b'/' => escape as char,
                b'b' => '\u{8}',
                b'f' => '\u{c}',
                b'n' => '\n',
                b'r' => '\r',
                b't' => '\t',
                b'u' => self.unicode()?,
                _ => return None,
            });
        }
    }
    fn hex(&mut self) -> Option<u32> {
        let digits = self.source.as_bytes().get(self.at..self.at + 4)?;
        let value = digits
            .iter()
            .try_fold(0, |sum, &d| Some(sum * 16 + (d as char).to_digit(16)?))?;
        self.at += 4;
        Some(value)
    }
    /// Half of a pair on its own is legal in JSON but is not a character.
    fn unicode(&mut self) -> Option<char> {
        let first = self.hex()?;
        if (0xd800..0xdc00).contains(&first) && self.source[self.at..].starts_with("\\u") {
            let back = self.at;
            self.at += 2;
            let second = self.hex()?;
            if (0xdc00..0xe000).contains(&second) {
                return char::from_u32(0x10000 + ((first - 0xd800) << 10) + second - 0xdc00);
            }
            self.at = back;
        }
        Some(char::from_u32(first).unwrap_or(char::REPLACEMENT_CHARACTER))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn values_keep_their_place() {
        let source = " { \"a\" : [1, -2.5e+3 ,true,null], \"b\\u0063\":\"x\\\"y\" }\n";
        let root = parse(source).unwrap();
        assert_eq!(&source[root.start..root.end], source.trim());
        let a = root.get("a").unwrap();
        assert_eq!(&source[a.start..a.end], "[1, -2.5e+3 ,true,null]");
        let list = a.list().unwrap();
        assert_eq!(&source[list[1].start..list[1].end], "-2.5e+3");
        assert_eq!(list[2].value, Value::Bool(true));
        assert_eq!(root.get("bc").unwrap().text(), Some("x\"y"));
        let entry = &root.map().unwrap()[1];
        assert!(source[entry.start..].starts_with("\"b\\u0063\""));
        assert!(root.get("c").is_none() && a.get("a").is_none());
        assert_eq!(
            parse("{\"a\":1,\"a\":\"z\"}")
                .unwrap()
                .get("a")
                .unwrap()
                .text(),
            Some("z")
        );
    }
    #[test]
    fn only_the_strict_format_is_read() {
        for source in [
            "",
            " ",
            "{",
            "}",
            "[1,]",
            "{\"a\":1,}",
            "{a:1}",
            "{'a':1}",
            "[1 2]",
            "01",
            "1.",
            ".5",
            "+1",
            "-",
            "1e",
            "tru",
            "nul",
            "[1]]",
            "{\"a\"}",
            "{\"a\" 1}",
            "\"\t\"",
            "\"\\x\"",
            "\"\\u12g4\"",
            "\"\\u12",
            "\"\\u+123\"",
            "\"\\",
            "\"abc",
            "// no\n{}",
            "{/* no */}",
            "\u{feff}{}",
            "{} {}",
            "NaN",
            "[,1]",
        ] {
            assert!(parse(source).is_none(), "{source:?}");
        }
        for source in [
            "0",
            "-0",
            "0.5",
            "1E-7",
            "[]",
            "{ }",
            "\"é\u{7f}🎧\"",
            "\t{}\r\n",
        ] {
            assert!(parse(source).is_some(), "{source:?}");
        }
    }
    #[test]
    fn characters_survive_their_escapes() {
        for (source, text) in [
            ("\"\\ud83c\\udfa7 \\u00e9\\/\\n\"", "🎧 é/\n"),
            ("\"\\ud83c\"", "\u{fffd}"),
            ("\"\\ud83c\\u0041\"", "\u{fffd}A"),
            ("\"\\ud83c\\ud83c\\udfa7\"", "\u{fffd}🎧"),
            ("\"\\udfa7x\"", "\u{fffd}x"),
        ] {
            assert_eq!(parse(source).unwrap().text(), Some(text), "{source}");
        }
        for text in ["", "a\"b\\c", "l'été\n\t\u{1}$HOME 🎧", "\u{7f}\u{2028}"] {
            assert_eq!(parse(&quote(text)).unwrap().text(), Some(text));
        }
    }
    #[test]
    fn depth_and_number_of_values_are_bounded() {
        let deep = |n| format!("{}{}", "[".repeat(n), "]".repeat(n));
        assert!(parse(&deep(DEPTH)).is_some());
        for n in [DEPTH + 2, 1_000_000] {
            assert!(parse(&deep(n)).is_none());
            assert!(parse(&"[".repeat(n)).is_none());
            assert!(parse(&"{\"a\":".repeat(n)).is_none());
        }
        assert!(parse(&format!("[{}0]", "0,".repeat(VALUES))).is_none());
    }
    #[test]
    fn a_cut_document_is_never_read_nor_a_panic() {
        let source = "{\"é\\ud83c\\udfa7\":[1.5e3,{\"b\":null}],\"c\":\"\\\\ü\"}";
        for end in (0..source.len()).filter(|&end| source.is_char_boundary(end)) {
            assert!(parse(&source[..end]).is_none(), "{end}");
        }
    }
}
