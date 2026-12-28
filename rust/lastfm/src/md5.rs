//! MD5 (RFC 1321), which Last.fm wants its requests signed with. Not for anything that must be safe.

const TURNS: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];

pub fn md5(text: &str) -> String {
    let mut bytes = text.as_bytes().to_vec();
    let bits = (bytes.len() as u64).wrapping_mul(8);
    bytes.push(0x80);
    while bytes.len() % 64 != 56 {
        bytes.push(0);
    }
    bytes.extend(bits.to_le_bytes());

    let mut sum: [u32; 4] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
    for block in bytes.as_chunks::<64>().0 {
        let word = |number: usize| u32::from_le_bytes([0, 1, 2, 3].map(|byte| block[number * 4 + byte]));
        let [mut a, mut b, mut c, mut d] = sum;
        for step in 0..64 {
            let (mixed, number) = match step / 16 {
                0 => (b & c | !b & d, step),
                1 => (d & b | !d & c, (5 * step + 1) % 16),
                2 => (b ^ c ^ d, (3 * step + 5) % 16),
                _ => (c ^ (b | !d), 7 * step % 16),
            };
            let constant = ((step as f64 + 1.0).sin().abs() * 4_294_967_296.0) as u32;
            let turned = a.wrapping_add(mixed).wrapping_add(constant).wrapping_add(word(number)).rotate_left(TURNS[step / 16][step % 4]);
            (a, d, c, b) = (d, c, b, b.wrapping_add(turned));
        }
        for (part, more) in sum.iter_mut().zip([a, b, c, d]) {
            *part = part.wrapping_add(more);
        }
    }
    sum.iter().flat_map(|part| part.to_le_bytes()).map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::md5;

    /// From the RFC, and lengths around the end of a block compared with `md5sum`
    #[test]
    fn known_sums() {
        assert_eq!(md5(""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5("a"), "0cc175b9c0f1b6a831c399e269772661");
        assert_eq!(md5("message digest"), "f96b697d7cb7938d525a2f31aaf161d0");
        assert_eq!(md5("12345678901234567890123456789012345678901234567890123456789012345678901234567890"), "57edf4a22be3c955ac49da2e2107b67a");
        assert_eq!(md5(&"x".repeat(55)), "04364420e25c512fd958a70738aa8f72");
        assert_eq!(md5(&"x".repeat(56)), "668a72d5ba17f08e62dabcafad6db14b");
        assert_eq!(md5(&"x".repeat(63)), "7dc2ca208106a2f703567bdff99d8981");
        assert_eq!(md5(&"x".repeat(64)), "c1bb4f81d892b2d57947682aeb252456");
        assert_eq!(md5(&"x".repeat(65)), "1bc932052302d074bdec39795fe00cf6");
    }
}
