pub(in super::super) fn crc32(data: &[u8]) -> u32 {
    let mut checksum = 0xffff_ffffu32;
    for &byte in data {
        checksum ^= u32::from(byte);
        for _ in 0..8 {
            checksum = if checksum & 1 != 0 {
                0xedb8_8320 ^ (checksum >> 1)
            } else {
                checksum >> 1
            };
        }
    }
    !checksum
}

pub(in super::super) fn png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(
        crate::numeric::to_usize(width * 3 + 1) * crate::numeric::to_usize(height),
    );
    for row in rgb.chunks(crate::numeric::to_usize(width) * 3) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut stream = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65535).collect();
    for (index, block) in blocks.iter().enumerate() {
        stream.push(u8::from(index + 1 == blocks.len()));
        stream.extend_from_slice(&crate::numeric::to_u16(block.len()).to_le_bytes());
        stream.extend_from_slice(&(!crate::numeric::to_u16(block.len())).to_le_bytes());
        stream.extend_from_slice(block);
    }
    let (mut checksum_low, mut checksum_high) = (1u32, 0u32);
    for &byte in &raw {
        checksum_low = (checksum_low + u32::from(byte)) % 65521;
        checksum_high = (checksum_high + checksum_low) % 65521;
    }
    stream.extend_from_slice(&((checksum_high << 16) | checksum_low).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8], data: &[u8]| {
        out.extend_from_slice(&crate::numeric::to_u32(data.len()).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &stream);
    chunk(b"IEND", &[]);
    out
}
