//! Zips written by hand, byte by byte, nothing checked: the hostile packages that no zip
//! writer would write. Std only, so that the example `tetx` can take it too.
//!
//! The layout is PKWARE's APPNOTE: a local header and the data for each entry, then the
//! central directory, then its end record. No zip64: at most 65,535 entries, each under 4 GiB.

/// One entry, as it is to be written.
#[derive(Debug, Clone)]
pub struct Raw {
    /// Its name's bytes.
    pub name: Vec<u8>,
    /// Its data as it is stored: deflated already, if `method` says so.
    pub data: Vec<u8>,
    /// 0, stored; 8, deflated; anything else, as it is.
    pub method: u16,
    /// The checksum it says.
    pub crc: u32,
    /// The size it says, unpacked.
    pub size: u32,
    /// Its Unix mode, made by Unix; 0 for none.
    pub mode: u32,
    /// The general-purpose flags: bit 0, encrypted.
    pub flags: u16,
}

impl Raw {
    /// A file stored as it is, its checksum and size right, mode 644.
    pub fn stored(name: &str, data: &[u8]) -> Self {
        Self {
            name: name.as_bytes().to_vec(),
            data: data.to_vec(),
            method: 0,
            crc: crc32(data),
            size: u32::try_from(data.len()).expect("under 4 GiB"),
            mode: 0o100_644,
            flags: 0,
        }
    }

    /// A file deflated in stored blocks (RFC 1951 §3.2.4): deflate that doesn't compress, its
    /// checksum and size right.
    pub fn deflated(name: &str, data: &[u8]) -> Self {
        let mut out = Vec::with_capacity(data.len() + data.len() / 65_535 * 5 + 5);
        let mut chunks = data.chunks(65_535).peekable();
        if chunks.peek().is_none() {
            out.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
        }
        while let Some(chunk) = chunks.next() {
            let last = chunks.peek().is_none();
            let len = u16::try_from(chunk.len()).expect("a block's length");
            out.push(u8::from(last));
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&(!len).to_le_bytes());
            out.extend_from_slice(chunk);
        }
        Self {
            method: 8,
            data: out,
            ..Self::stored(name, data)
        }
    }

    /// The same, saying it unpacks to `size`.
    pub fn saying(mut self, size: u32) -> Self {
        self.size = size;
        self
    }
}

/// The zip of `entries`, in order.
pub fn zip(entries: &[Raw]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for entry in entries {
        let offset = u32::try_from(out.len()).expect("under 4 GiB");
        let compressed = u32::try_from(entry.data.len()).expect("under 4 GiB");
        let name_len = u16::try_from(entry.name.len()).expect("a short name");
        // The local header.
        put32(&mut out, 0x0403_4b50);
        put16(&mut out, 20);
        put16(&mut out, entry.flags);
        put16(&mut out, entry.method);
        put16(&mut out, 0);
        put16(&mut out, 0x21);
        put32(&mut out, entry.crc);
        put32(&mut out, compressed);
        put32(&mut out, entry.size);
        put16(&mut out, name_len);
        put16(&mut out, 0);
        out.extend_from_slice(&entry.name);
        out.extend_from_slice(&entry.data);
        // Its central header, made by Unix (3) when it has a mode.
        put32(&mut central, 0x0201_4b50);
        put16(&mut central, if entry.mode == 0 { 20 } else { 3 << 8 | 20 });
        put16(&mut central, 20);
        put16(&mut central, entry.flags);
        put16(&mut central, entry.method);
        put16(&mut central, 0);
        put16(&mut central, 0x21);
        put32(&mut central, entry.crc);
        put32(&mut central, compressed);
        put32(&mut central, entry.size);
        put16(&mut central, name_len);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put32(&mut central, entry.mode << 16);
        put32(&mut central, offset);
        central.extend_from_slice(&entry.name);
    }
    let start = u32::try_from(out.len()).expect("under 4 GiB");
    let count = u16::try_from(entries.len()).expect("at most 65,535 entries");
    let size = u32::try_from(central.len()).expect("under 4 GiB");
    out.extend_from_slice(&central);
    put32(&mut out, 0x0605_4b50);
    put16(&mut out, 0);
    put16(&mut out, 0);
    put16(&mut out, count);
    put16(&mut out, count);
    put32(&mut out, size);
    put32(&mut out, start);
    put16(&mut out, 0);
    out
}

/// The CRC-32 of zip and PNG (ISO 3309), bit by bit.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                crc >> 1 ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// The first 64 bytes of an ELF file: 64-bit, little-endian, of type `e_type` for `machine`.
pub fn elf(e_type: u16, machine: u16) -> Vec<u8> {
    let mut head = vec![0_u8; 64];
    head[..4].copy_from_slice(b"\x7fELF");
    head[4] = 2;
    head[5] = 1;
    head[6] = 1;
    head[16..18].copy_from_slice(&e_type.to_le_bytes());
    head[18..20].copy_from_slice(&machine.to_le_bytes());
    head
}

fn put16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}
