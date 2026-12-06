//! The title picture in `assets/`, and what happens with bytes that are not one.

use app::splash::decode_splash;

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/images/splash.jpg"
);

/// The MD5 checksum of RFC 1321, enough to tell that the file is the very one.
fn md5(data: &[u8]) -> String {
    const SHIFTS: [[u32; 4]; 4] = [
        [7, 12, 17, 22],
        [5, 9, 14, 20],
        [4, 11, 16, 23],
        [6, 10, 15, 21],
    ];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend((data.len() as u64 * 8).to_le_bytes());
    let mut state = [0x6745_2301u32, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    for block in message.chunks(64) {
        let word = |i: usize| u32::from_le_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
        let [mut a, mut b, mut c, mut d] = state;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let constant = (((i as f64 + 1.0).sin().abs()) * 4_294_967_296.0) as u32;
            let sum = a
                .wrapping_add(f)
                .wrapping_add(constant)
                .wrapping_add(word(g));
            (a, d, c) = (d, c, b);
            b = b.wrapping_add(sum.rotate_left(SHIFTS[i / 16][i % 4]));
        }
        for (total, part) in state.iter_mut().zip([a, b, c, d]) {
            *total = total.wrapping_add(part);
        }
    }
    state
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The markers of the segments that come before the compressed picture.
fn segments(jpeg: &[u8]) -> Vec<u8> {
    let mut markers = Vec::new();
    let mut i = 2;
    while jpeg[i + 1] != 0xDA {
        assert_eq!(jpeg[i], 0xFF);
        markers.push(jpeg[i + 1]);
        i += 2 + usize::from(u16::from_be_bytes([jpeg[i + 2], jpeg[i + 3]]));
    }
    markers
}

#[test]
fn the_checksum_is_the_usual_one() {
    assert_eq!(md5(b""), "d41d8cd98f00b204e9800998ecf8427e");
    assert_eq!(md5(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
}

#[test]
fn the_picture_is_the_expected_file_and_carries_nothing_extra() {
    let bytes = std::fs::read(FILE).unwrap();
    assert_eq!(md5(&bytes), "52bc33d23862defd7cda7911995e6dbb");
    assert!(!segments(&bytes).contains(&0xEB));
}

#[test]
fn the_picture_decodes() {
    let picture = decode_splash(&std::fs::read(FILE).unwrap()).unwrap();
    assert_eq!((picture.width, picture.height), (2752, 1536));
    assert_eq!(picture.rgba.len(), 16_908_288);
    assert!(picture.rgba.chunks(4).all(|p| p[3] == 255));
}

#[test]
fn broken_bytes_are_an_error_and_not_a_crash() {
    let whole = std::fs::read(FILE).unwrap();
    let junk = [7u8; 100];
    for bytes in [&[][..], &junk, &whole[..300], &whole[..whole.len() / 2]] {
        assert!(decode_splash(bytes).is_err(), "{} bytes", bytes.len());
    }
}
