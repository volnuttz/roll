//! Tray and dice colours offered by the theme panels of both the window and
//! the TUI.

/// Tray colours offered by the theme panels.
pub(crate) const TRAYS: [(&str, [u8; 3]); 6] = [
    ("Crimson", [0x9c, 0x1d, 0x22]),
    ("Forest", [0x1f, 0x5a, 0x3a]),
    ("Navy", [0x1d, 0x35, 0x63]),
    ("Plum", [0x4f, 0x24, 0x59]),
    ("Charcoal", [0x2b, 0x2b, 0x2e]),
    ("Sand", [0xa8, 0x87, 0x5e]),
];

/// Dice colours offered by the theme panels.
pub(crate) const DICE: [(&str, [u8; 3]); 7] = [
    ("Ivory", [0xef, 0xe6, 0xd8]),
    ("Onyx", [0x1d, 0x1d, 0x20]),
    ("Ruby", [0xb3, 0x17, 0x2b]),
    ("Sapphire", [0x1f, 0x4f, 0xb5]),
    ("Emerald", [0x17, 0x80, 0x4a]),
    ("Gold", [0xd9, 0xa5, 0x20]),
    ("Amethyst", [0x6b, 0x3f, 0xa0]),
];

/// Black or white, whichever reads better on `c`.
pub(crate) fn ink_for(c: [u8; 3]) -> [u8; 3] {
    let lin = |v: u8| {
        let x = f32::from(v) / 255.0;
        if x <= 0.039_28 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2]);
    if luminance > 0.35 {
        [0, 0, 0]
    } else {
        [255, 255, 255]
    }
}

/// Total and label colour for a natural 20 (gold) or natural 1 (ice blue),
/// on the dark or light background.
pub(crate) fn natural_rgb(twenty: bool, light: bool) -> [u8; 3] {
    match (twenty, light) {
        (true, false) => [0xf6, 0xc6, 0x45],
        (true, true) => [0xa6, 0x72, 0x00],
        (false, false) => [0x7d, 0xb6, 0xff],
        (false, true) => [0x23, 0x5c, 0xb8],
    }
}

/// The ring or glow around a die that rolled a natural 20 (gold) or 1 (sky
/// blue). It sits on the felt, not the page, so it is the same in dark and
/// light mode, and bright enough to stand out on every tray colour.
pub(crate) fn natural_ring_rgb(twenty: bool) -> [u8; 3] {
    if twenty {
        [0xf6, 0xc6, 0x45]
    } else {
        [0x4d, 0xb8, 0xff]
    }
}
