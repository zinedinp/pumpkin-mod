//! The encoding the Melon channels share: `VarInt`s and `VarInt`-prefixed UTF-8 strings, as
//! in Minecraft's packets.

pub(super) const fn take<'a>(r: &mut &'a [u8], n: usize) -> Result<&'a [u8], &'static str> {
    if r.len() < n {
        return Err("truncated");
    }
    let (head, rest) = r.split_at(n);
    *r = rest;
    Ok(head)
}

pub(super) fn write_var_int(out: &mut Vec<u8>, value: i32) {
    let mut v = value as u32;
    loop {
        if v & !0x7f == 0 {
            out.push(v as u8);
            return;
        }
        out.push((v as u8 & 0x7f) | 0x80);
        v >>= 7;
    }
}

pub(super) fn read_var_int(r: &mut &[u8]) -> Result<i32, &'static str> {
    let mut value = 0u32;
    for shift in (0..35).step_by(7) {
        let byte = take(r, 1)?[0];
        value |= u32::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(value as i32);
        }
    }
    Err("VarInt too long")
}

/// A count of at most `max`.
pub(super) fn read_len(r: &mut &[u8], max: usize) -> Result<usize, &'static str> {
    usize::try_from(read_var_int(r)?)
        .ok()
        .filter(|n| *n <= max)
        .ok_or("length out of range")
}

pub(super) fn write_str(out: &mut Vec<u8>, s: &str) {
    write_var_int(out, s.len() as i32);
    out.extend_from_slice(s.as_bytes());
}

/// A string of at most `max` bytes.
pub(super) fn read_str(r: &mut &[u8], max: usize) -> Result<String, &'static str> {
    let len = read_len(r, max)?;
    let bytes = take(r, len)?;
    String::from_utf8(bytes.to_vec()).map_err(|_| "text not UTF-8")
}
