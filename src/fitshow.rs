pub const START: &[u8] = &[0x53, 1, 0, 0, 0, 0, 0, 0, 0, 0];
pub const STOP: &[u8] = &[0x53, 3];
pub const STATUS: &[u8] = &[0x51];
// Set to 1 / 1.60934 for devices using mph.
pub const SCALE: f64 = 1.0;

pub fn frame(payload: &[u8]) -> Vec<u8> {
    let checksum = payload.iter().fold(0, |x, b| x ^ b);
    [&[2][..], payload, &[checksum, 3]].concat()
}
pub fn decode(bytes: &[u8]) -> Option<&[u8]> {
    if bytes.len() < 5 {
        return None;
    }
    let p = &bytes[1..bytes.len() - 2];
    (frame(p) == bytes).then_some(p)
}
pub fn speed(kmh: f64, incline: u8) -> Vec<u8> {
    assert!((1.0..=6.0).contains(&kmh));
    vec![
        0x53,
        2,
        (kmh * SCALE * 10.).round_ties_even() as u8,
        incline,
    ]
}
#[test]
fn packets() {
    assert_eq!(frame(STATUS), [2, 81, 81, 3]);
    assert_eq!(frame(STOP), [2, 83, 3, 80, 3]);
    assert_eq!(decode(&frame(START)), Some(START));
    assert_eq!(decode(&[2, 83, 3, 81, 3]), None);
    assert_eq!(decode(&[2, 3]), None);
    assert_eq!(speed(4.2, 0), [83, 2, 42, 0]);
    assert_eq!(speed(3., 255), [83, 2, 30, 255]);
}
