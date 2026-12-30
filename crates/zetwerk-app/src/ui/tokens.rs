//! Grondwet 6.1, articles 2–5 and 10.2. Sizes are logical pixels.
//! Chrome uses one Typst point per logical pixel, independently of page zoom.

pub const SIDE: &str = "#2a2a2c";
pub const FRAME_TOP: &str = "#3d3d3f";
pub const BASE: &str = "#303033";
pub const FLOAT: &str = "#38383c";
pub const RAISED: &str = "#45454a";
pub const PICKED: &str = "#56565c";
pub const LINE: &str = "#4b4b51";
pub const EDGE: &str = "#6b6b73";
pub const DIM: &str = "#96969e";
pub const QUIET: &str = "#c0c0c6";
pub const TEXT: &str = "#f4f4f5";
pub const RED: &str = "#f0623f";
pub const YELLOW: &str = "#f2b632";
pub const GREEN: &str = "#4cc76a";
pub const BLUE: &str = "#5e94ff";
pub const PURPLE: &str = "#9b6bf2";
pub const PINK: &str = "#ee5fa0";
pub const RED_WORDS: &str = "#ff9c82";
pub const BLUE_WORDS: &str = "#a3c3ff";
pub const PURPLE_WORDS: &str = "#c5abfa";
pub const PINK_WORDS: &str = "#f79cc4";

pub const HERE: &str = BLUE;
pub const HERE_BAND: [u8; 3] = mix(SIDE, HERE, 36);
pub const HERE_EDGE: [u8; 3] = blend(HERE_BAND, rgb(HERE), 45);

pub const PAPER: &str = "#ffffff";
pub const BLACK: &str = "#000000";
pub const INK: &str = "#1b1b19";
pub const PAPER_GREY: &str = "#66645d";
pub const PAPER_RED: &str = "#c2452a";
pub const PAPER_YELLOW: &str = "#8a6a12";
pub const PAPER_GREEN: &str = "#3b7a45";
pub const PAPER_BLUE: &str = "#2f62cf";
pub const PAPER_PURPLE: &str = "#7a4fc0";
pub const PAPER_PINK: &str = "#b03a78";
pub const PAPER_MATCH: [u8; 4] = rgba("#ffd84d", 0xcc);
pub const PAPER_SELECTION: [u8; 4] = rgba(PAPER_BLUE, 0x33);

pub const SANS: &str = "Source Sans 3";
pub const MONO: &str = "Source Code Pro";
pub const BODY: f64 = 14.0;
pub const SMALL: f64 = 12.0;
pub const TYPE_LINE: f64 = 16.0;
pub const CODE: f64 = 13.0;
pub const CODE_ROW: f64 = 19.0;
pub const ROW: f64 = 27.0;
pub const HEAD: f64 = 40.0;
pub const BAR: f64 = 34.0;
pub const BAR_GAP: f64 = 16.0;
pub const COMMAND_LABEL: f64 = 64.0;
pub const MODE_LINE: f64 = 3.0;
pub const SHEET_GAP: f64 = 6.0;
pub const CORNER_PAGE: f64 = 12.0;
pub const CORNER_ROW: f64 = 7.0;
pub const PANEL_AWAY: f64 = 8.0;
pub const LIGHT_HEIGHT: f64 = 240.0;
// Spread, blur radius and opacity. Window shadows have no offset.
pub const SHADOW_WINDOW: [(f64, f64, f64); 3] =
    [(1.0, 0.0, 0.20), (0.0, 12.0, 0.40), (0.0, 30.0, 0.27)];

/// The same colour as a Typst string and as compositor bytes.
pub const fn rgb(hex: &str) -> [u8; 3] {
    const fn digit(c: u8) -> u8 {
        match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            _ => panic!("invalid colour"),
        }
    }
    let b = hex.as_bytes();
    assert!(b.len() == 7 && b[0] == b'#');
    [
        digit(b[1]) * 16 + digit(b[2]),
        digit(b[3]) * 16 + digit(b[4]),
        digit(b[5]) * 16 + digit(b[6]),
    ]
}

pub const fn rgba(hex: &str, alpha: u8) -> [u8; 4] {
    let [r, g, b] = rgb(hex);
    [r, g, b, alpha]
}

pub const fn mix(base: &str, mark: &str, percent: u16) -> [u8; 3] {
    blend(rgb(base), rgb(mark), percent)
}

const fn blend(base: [u8; 3], mark: [u8; 3], percent: u16) -> [u8; 3] {
    let mut out = [0; 3];
    let mut i = 0;
    while i < 3 {
        out[i] = ((base[i] as u16 * (100 - percent) + mark[i] as u16 * percent + 50) / 100) as u8;
        i += 1;
    }
    out
}
pub const PANE_GAP: f64 = 8.0;
pub const PANE_PAD: f64 = 5.0;
pub const PANE_HEAD: f64 = 28.0;
pub const CORNER_PANE: f64 = 8.0;
pub const CORNER_FLOAT: f64 = 10.0;
pub const PANEL_SEARCH: f64 = 540.0;
pub const LAYER_LIMIT: f64 = 0.68;
pub const THUMB: f64 = 112.0;
pub const SHADOW_LIFTED: [(f64, f64, f64); 3] =
    [(1.0, 0.0, 0.27), (0.0, 18.0, 0.60), (0.0, 52.0, 0.60)];
// Vertical offset, blur radius and opacity.
pub const SHADOW_CARD: [(f64, f64, f64); 2] = [(1.0, 2.0, 0.20), (2.0, 8.0, 0.20)];
pub const SHADOW_FLOAT: [(f64, f64, f64); 2] = [(3.0, 10.0, 0.27), (18.0, 42.0, 0.45)];
pub const TRACK: f64 = 100.0;
pub const READOUT: f64 = 76.0;
pub const SLIDER_MIN: f64 = 390.0;

// Grondwet §9.3, milliseconds.
pub const ARRIVE: u64 = 200;
pub const GLIDE: u64 = 180;
pub const RELEASE: u64 = 300;
pub const SORT: u64 = 140;
pub const LEAVE: u64 = 90;
pub const GO: u64 = 120;
pub const LABEL_DELAY: u64 = 350;
