//! The binary format where the game keeps its worlds and servers. What is not understood is written
//! back as it was.

use std::io::Read;

use basalt_core::error::AppError;
use flate2::read::GzDecoder;

/// Neither a list of servers nor a `level.dat` comes close.
const MAX_SIZE: u64 = 64 << 20;
/// The game allows 512, but its own files have around ten. Each level takes stack.
const MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float([u8; 4]),
    Double([u8; 8]),
    Bytes(Vec<u8>),
    /// As it is in the file, see [`text`].
    Text(Vec<u8>),
    /// Kind of its elements, which matters when it is empty.
    List(u8, Vec<Tag>),
    Compound(Compound),
    Ints(Vec<[u8; 4]>),
    Longs(Vec<[u8; 8]>),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Compound(Vec<(Vec<u8>, Tag)>);

impl Compound {
    pub fn get(&self, name: &str) -> Option<&Tag> {
        let found = self.0.iter().find(|(key, _)| key == name.as_bytes());
        found.map(|(_, tag)| tag)
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut Tag> {
        let found = self.0.iter_mut().find(|(key, _)| key == name.as_bytes());
        found.map(|(_, tag)| tag)
    }

    pub fn set(&mut self, name: &str, tag: Tag) {
        match self.get_mut(name) {
            Some(old) => *old = tag,
            None => self.0.push((name.into(), tag)),
        }
    }

    pub fn remove(&mut self, name: &str) {
        self.0.retain(|(key, _)| key != name.as_bytes());
    }

    pub fn compound(&self, name: &str) -> Option<&Compound> {
        match self.get(name)? {
            Tag::Compound(inside) => Some(inside),
            _ => None,
        }
    }

    pub fn text(&self, name: &str) -> Option<String> {
        match self.get(name)? {
            Tag::Text(bytes) => Some(decode(bytes)),
            _ => None,
        }
    }

    pub fn number(&self, name: &str) -> Option<i64> {
        Some(match self.get(name)? {
            Tag::Byte(n) => (*n).into(),
            Tag::Short(n) => (*n).into(),
            Tag::Int(n) => (*n).into(),
            Tag::Long(n) => *n,
            _ => return None,
        })
    }

    pub fn flag(&self, name: &str) -> bool {
        self.number(name).is_some_and(|n| n != 0)
    }
}

pub(crate) fn text(value: &str) -> Tag {
    Tag::Text(encode(value))
}

/// Java writes the characters outside the basic plane as two halves of three bytes each.
fn decode(bytes: &[u8]) -> String {
    let mut units = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(&first) = bytes.get(at) {
        let next = |n: usize| u16::from(bytes.get(at + n).copied().unwrap_or(0) & 0x3f);
        let first16 = u16::from(first);
        let (unit, length) = match first {
            0..0x80 => (first16, 1),
            0xc0..0xe0 => ((first16 & 0x1f) << 6 | next(1), 2),
            0xe0..0xf0 => ((first16 & 0x0f) << 12 | next(1) << 6 | next(2), 3),
            _ => (0xfffd, 1),
        };
        units.push(unit);
        at += length;
    }
    String::from_utf16_lossy(&units)
}

fn encode(value: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len());
    for unit in value.encode_utf16() {
        let [high, low] = unit.to_be_bytes();
        match unit {
            1..0x80 => out.push(low),
            0 | 0x80..0x800 => out.extend([0xc0 | (high << 2) | (low >> 6), 0x80 | (low & 0x3f)]),
            _ => out.extend([
                0xe0 | (high >> 4),
                0x80 | ((high & 0x0f) << 2) | (low >> 6),
                0x80 | (low & 0x3f),
            ]),
        }
    }
    out
}

fn damaged() -> AppError {
    AppError::InvalidData("NBT".into())
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], AppError> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or_else(damaged)?;
        self.0 = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], AppError> {
        self.take(N)?.try_into().map_err(|_| damaged())
    }

    fn kind(&mut self) -> Result<u8, AppError> {
        Ok(self.array::<1>()?[0])
    }

    fn length(&mut self) -> Result<usize, AppError> {
        // The game takes a negative length as empty.
        Ok(usize::try_from(i32::from_be_bytes(self.array()?)).unwrap_or(0))
    }

    fn name(&mut self) -> Result<Vec<u8>, AppError> {
        let length = u16::from_be_bytes(self.array()?);
        Ok(self.take(length.into())?.to_vec())
    }

    /// Checks that they fit before reserving memory for them.
    fn many<const N: usize>(&mut self) -> Result<Vec<[u8; N]>, AppError> {
        let count = self.length()?;
        let bytes = self.take(count.checked_mul(N).ok_or_else(damaged)?)?;
        Ok(bytes.as_chunks::<N>().0.to_vec())
    }

    fn compound(&mut self, depth: usize) -> Result<Compound, AppError> {
        let mut inside = Vec::new();
        loop {
            let kind = self.kind()?;
            if kind == 0 {
                return Ok(Compound(inside));
            }
            inside.push((self.name()?, self.tag(kind, depth + 1)?));
        }
    }

    fn tag(&mut self, kind: u8, depth: usize) -> Result<Tag, AppError> {
        if depth > MAX_DEPTH {
            return Err(damaged());
        }
        Ok(match kind {
            1 => Tag::Byte(i8::from_be_bytes(self.array()?)),
            2 => Tag::Short(i16::from_be_bytes(self.array()?)),
            3 => Tag::Int(i32::from_be_bytes(self.array()?)),
            4 => Tag::Long(i64::from_be_bytes(self.array()?)),
            5 => Tag::Float(self.array()?),
            6 => Tag::Double(self.array()?),
            7 => {
                let count = self.length()?;
                Tag::Bytes(self.take(count)?.to_vec())
            }
            8 => Tag::Text(self.name()?),
            9 => {
                let (kind, count) = (self.kind()?, self.length()?);
                // A list of nothing would not use any byte, however long it says it is.
                if kind == 0 && count > 0 {
                    return Err(damaged());
                }
                let items = (0..count).map(|_| self.tag(kind, depth + 1));
                Tag::List(kind, items.collect::<Result<_, _>>()?)
            }
            10 => Tag::Compound(self.compound(depth)?),
            11 => Tag::Ints(self.many()?),
            12 => Tag::Longs(self.many()?),
            _ => return Err(damaged()),
        })
    }
}

/// Reads a file, compressed or not.
pub(crate) fn read(bytes: &[u8]) -> Result<Compound, AppError> {
    let mut plain = Vec::new();
    let bytes = if bytes.starts_with(&[0x1f, 0x8b]) {
        GzDecoder::new(bytes)
            .take(MAX_SIZE + 1)
            .read_to_end(&mut plain)?;
        &plain
    } else {
        bytes
    };
    if bytes.len() as u64 > MAX_SIZE {
        return Err(damaged());
    }
    let mut reader = Reader(bytes);
    if reader.kind()? != 10 {
        return Err(damaged());
    }
    reader.name()?;
    reader.compound(0)
}

fn kind_of(tag: &Tag) -> u8 {
    match tag {
        Tag::Byte(_) => 1,
        Tag::Short(_) => 2,
        Tag::Int(_) => 3,
        Tag::Long(_) => 4,
        Tag::Float(_) => 5,
        Tag::Double(_) => 6,
        Tag::Bytes(_) => 7,
        Tag::Text(_) => 8,
        Tag::List(..) => 9,
        Tag::Compound(_) => 10,
        Tag::Ints(_) => 11,
        Tag::Longs(_) => 12,
    }
}

fn put_length(out: &mut Vec<u8>, length: usize) -> Result<(), AppError> {
    let length = i32::try_from(length).map_err(|_| damaged())?;
    out.extend(length.to_be_bytes());
    Ok(())
}

fn put_name(out: &mut Vec<u8>, name: &[u8]) -> Result<(), AppError> {
    let length = u16::try_from(name.len())
        .map_err(|_| AppError::InvalidInput("the text is too long".into()))?;
    out.extend(length.to_be_bytes());
    out.extend(name);
    Ok(())
}

fn put_compound(out: &mut Vec<u8>, compound: &Compound) -> Result<(), AppError> {
    for (name, tag) in &compound.0 {
        out.push(kind_of(tag));
        put_name(out, name)?;
        put(out, tag)?;
    }
    out.push(0);
    Ok(())
}

fn put(out: &mut Vec<u8>, tag: &Tag) -> Result<(), AppError> {
    match tag {
        Tag::Byte(n) => out.extend(n.to_be_bytes()),
        Tag::Short(n) => out.extend(n.to_be_bytes()),
        Tag::Int(n) => out.extend(n.to_be_bytes()),
        Tag::Long(n) => out.extend(n.to_be_bytes()),
        Tag::Float(raw) => out.extend(raw),
        Tag::Double(raw) => out.extend(raw),
        Tag::Bytes(bytes) => {
            put_length(out, bytes.len())?;
            out.extend(bytes);
        }
        Tag::Text(bytes) => put_name(out, bytes)?,
        Tag::List(kind, items) => {
            out.push(*kind);
            put_length(out, items.len())?;
            for item in items {
                put(out, item)?;
            }
        }
        Tag::Compound(inside) => put_compound(out, inside)?,
        Tag::Ints(items) => {
            put_length(out, items.len())?;
            out.extend(items.as_flattened());
        }
        Tag::Longs(items) => {
            put_length(out, items.len())?;
            out.extend(items.as_flattened());
        }
    }
    Ok(())
}

/// Without compression, like the list of servers.
pub(crate) fn write(root: &Compound) -> Result<Vec<u8>, AppError> {
    let mut out = vec![10, 0, 0];
    put_compound(&mut out, root)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_everything_it_reads() {
        let mut root = Compound::default();
        root.set("byte", Tag::Byte(-1));
        root.set("short", Tag::Short(-2));
        root.set("int", Tag::Int(-3));
        root.set("long", Tag::Long(i64::MIN));
        root.set("float", Tag::Float([1, 2, 3, 4]));
        root.set("double", Tag::Double([1; 8]));
        root.set("bytes", Tag::Bytes(vec![1, 2]));
        root.set("text", text("ñ 😀 \0"));
        root.set("empty", Tag::List(0, vec![]));
        root.set("list", Tag::List(3, vec![Tag::Int(1), Tag::Int(2)]));
        root.set("inside", Tag::Compound(Compound::default()));
        root.set("ints", Tag::Ints(vec![[1; 4]]));
        root.set("longs", Tag::Longs(vec![[2; 8]; 2]));
        let bytes = write(&root).unwrap();
        let again = read(&bytes).unwrap();
        assert_eq!(again, root);
        assert_eq!(again.text("text").unwrap(), "ñ 😀 \0");
        // The way Java writes them.
        assert_eq!(encode("\0"), [0xc0, 0x80]);
        assert_eq!(encode("😀"), [0xed, 0xa0, 0xbd, 0xed, 0xb8, 0x80]);
    }

    #[test]
    fn refuses_damaged_files() {
        let deep = [&[10, 0, 0][..], &[10, 0, 0].repeat(2000)].concat();
        for bad in [
            &b""[..],
            b"\x01\0\0\0",
            b"\x0a\0\0\x03\0\x01a\0",
            // Lengths that would take all the memory.
            b"\x0a\0\0\x07\0\x01a\x7f\xff\xff\xff",
            b"\x0a\0\0\x0c\0\x01a\x7f\xff\xff\xff",
            b"\x0a\0\0\x09\0\x01a\0\x7f\xff\xff\xff",
            b"\x0a\0\0\x0d\0\x01a",
            &deep,
        ] {
            assert!(read(bad).is_err(), "{bad:?}");
        }
    }
}
