//! Fonts used only by the speed test card renderer.

/// The fonts the card names: "Bricolage Grotesque 96pt" (SemiBold, headlines), "Bricolage Grotesque" (Regular, lines) and
/// "Doto" (Black, the big numbers).
pub static FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/BricolageGrotesque96pt-SemiBold.otf"),
    include_bytes!("../assets/fonts/BricolageGrotesque-Regular.otf"),
    include_bytes!("../assets/fonts/Doto-Black.ttf"),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_fonts_are_there() {
        for f in super::FONTS {
            assert!(f.len() > 10_000 && (f.starts_with(b"OTTO") || f.starts_with(&[0, 1, 0, 0])));
        }
    }
}
