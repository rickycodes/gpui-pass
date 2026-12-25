pub(crate) fn byte_at_utf16(text: &str, offset: usize) -> usize {
    let mut utf16 = 0;
    for (byte, character) in text.char_indices() {
        if utf16 + character.len_utf16() > offset {
            return byte;
        }
        utf16 += character.len_utf16();
    }
    text.len()
}

pub(crate) fn utf16_at_byte(text: &str, offset: usize) -> usize {
    text[..offset].encode_utf16().count()
}
