//! The curated theme palettes for the 25-theme set (spec §21.18.3; R91, D59).
//! Generated from the theme bench
//! (`docs/archive/1-specification/02-research/data/theme-palettes.json`) plus the Tron Legacy
//! fan palette (`tron-legacy` has no bench entry). Each entry is (id, attribution, bg, fg,
//! ansi0..ansi15); roles are derived by `palette::theme_from_palette`.

/// One curated palette: id, attribution, bg, fg, and the 16 ANSI colours.
#[derive(Debug, Clone, Copy)]
pub struct PaletteData {
    pub id: &'static str,
    pub attribution: &'static str,
    pub bg: &'static str,
    pub fg: &'static str,
    pub ansi: [&'static str; 16],
}

/// The bench-derived palettes (`catppuccin-mocha` and `gruvbox-dark` are hand-tuned in `theme.rs`).
pub const CURATED: [PaletteData; 23] = [
    PaletteData {
        id: "vesper",
        attribution: "port of Vesper (MIT)",
        bg: "#101010",
        fg: "#ffffff",
        ansi: [
            "#101010", "#f5a191", "#90b99f", "#e6b99d", "#aca1cf", "#e29eca", "#ea83a5", "#a0a0a0",
            "#7e7e7e", "#ff8080", "#99ffe4", "#ffc799", "#b9aeda", "#ecaad6", "#f591b2", "#ffffff",
        ],
    },
    PaletteData {
        id: "kanagawa-wave",
        attribution: "port of Kanagawa Wave (MIT)",
        bg: "#1f1f28",
        fg: "#dcd7ba",
        ansi: [
            "#090618", "#c34043", "#76946a", "#c0a36e", "#7e9cd8", "#957fb8", "#6a9589", "#c8c093",
            "#727169", "#e82424", "#98bb6c", "#e6c384", "#7fb4ca", "#938aa9", "#7aa89f", "#dcd7ba",
        ],
    },
    PaletteData {
        id: "flexoki-light",
        attribution: "port of Flexoki Light (MIT)",
        bg: "#fffcf0",
        fg: "#100f0f",
        ansi: [
            "#100f0f", "#af3029", "#66800b", "#ad8301", "#205ea6", "#a02f6f", "#24837b", "#6f6e69",
            "#b7b5ac", "#d14d41", "#879a39", "#d0a215", "#4385be", "#ce5d97", "#3aa99f", "#cecdc3",
        ],
    },
    PaletteData {
        id: "flexoki-dark",
        attribution: "port of Flexoki Dark (MIT)",
        bg: "#100f0f",
        fg: "#cecdc3",
        ansi: [
            "#100f0f", "#d14d41", "#879a39", "#d0a215", "#4385be", "#ce5d97", "#3aa99f", "#878580",
            "#575653", "#af3029", "#66800b", "#ad8301", "#205ea6", "#a02f6f", "#24837b", "#cecdc3",
        ],
    },
    PaletteData {
        id: "synthwave-84",
        attribution: "port of Synthwave (MIT)",
        bg: "#000000",
        fg: "#dad9c7",
        ansi: [
            "#000000", "#f6188f", "#1ebb2b", "#fdf834", "#2186ec", "#f85a21", "#12c3e2", "#ffffff",
            "#7f7094", "#f841a0", "#25c141", "#fdf454", "#2f9ded", "#f97137", "#19cde6", "#ffffff",
        ],
    },
    PaletteData {
        id: "rose-pine",
        attribution: "port of Rose Pine (MIT)",
        bg: "#191724",
        fg: "#e0def4",
        ansi: [
            "#26233a", "#eb6f92", "#31748f", "#f6c177", "#9ccfd8", "#c4a7e7", "#ebbcba", "#e0def4",
            "#6e6a86", "#eb6f92", "#31748f", "#f6c177", "#9ccfd8", "#c4a7e7", "#ebbcba", "#e0def4",
        ],
    },
    PaletteData {
        id: "everforest-dark",
        attribution: "port of Everforest Dark Med (MIT)",
        bg: "#232a2e",
        fg: "#d3c6aa",
        ansi: [
            "#7a8478", "#e67e80", "#a7c080", "#dbbc7f", "#7fbbb3", "#d699b6", "#83c092", "#f2efdf",
            "#a6b0a0", "#f85552", "#8da101", "#dfa000", "#3a94c5", "#df69ba", "#35a77c", "#fffbef",
        ],
    },
    PaletteData {
        id: "synthwave-everything",
        attribution: "port of Synthwave Everything (MIT)",
        bg: "#2a2139",
        fg: "#f0eff1",
        ansi: [
            "#fefefe", "#f97e72", "#72f1b8", "#fede5d", "#6d77b3", "#c792ea", "#f772e0", "#fefefe",
            "#fefefe", "#f88414", "#72f1b8", "#fff951", "#36f9f6", "#e1acff", "#f92aad", "#fefefe",
        ],
    },
    PaletteData {
        id: "rose-pine-moon",
        attribution: "port of Rose Pine Moon (MIT)",
        bg: "#232136",
        fg: "#e0def4",
        ansi: [
            "#393552", "#eb6f92", "#3e8fb0", "#f6c177", "#9ccfd8", "#c4a7e7", "#ea9a97", "#e0def4",
            "#6e6a86", "#eb6f92", "#3e8fb0", "#f6c177", "#9ccfd8", "#c4a7e7", "#ea9a97", "#e0def4",
        ],
    },
    PaletteData {
        id: "rose-pine-dawn",
        attribution: "port of Rose Pine Dawn (MIT)",
        bg: "#faf4ed",
        fg: "#575279",
        ansi: [
            "#f2e9e1", "#b4637a", "#286983", "#ea9d34", "#56949f", "#907aa9", "#d7827e", "#575279",
            "#9893a5", "#b4637a", "#286983", "#ea9d34", "#56949f", "#907aa9", "#d7827e", "#575279",
        ],
    },
    PaletteData {
        id: "oxocarbon",
        attribution: "port of Oxocarbon (MIT)",
        bg: "#161616",
        fg: "#f2f4f8",
        ansi: [
            "#161616", "#00dfdb", "#00b4ff", "#ff4297", "#00c15a", "#c693ff", "#ff74b8", "#f2f4f8",
            "#585858", "#00dfdb", "#00b4ff", "#ff4297", "#00c15a", "#c693ff", "#ff74b8", "#f2f4f8",
        ],
    },
    PaletteData {
        id: "gruvbox-light",
        attribution: "port of Gruvbox Light (MIT)",
        bg: "#fbf1c7",
        fg: "#3c3836",
        ansi: [
            "#fbf1c7", "#cc241d", "#98971a", "#d79921", "#458588", "#b16286", "#689d6a", "#7c6f64",
            "#928374", "#9d0006", "#79740e", "#b57614", "#076678", "#8f3f71", "#427b58", "#3c3836",
        ],
    },
    PaletteData {
        id: "catppuccin-latte",
        attribution: "port of Catppuccin Latte (MIT)",
        bg: "#eff1f5",
        fg: "#4c4f69",
        ansi: [
            "#bcc0cc", "#d20f39", "#40a02b", "#df8e1d", "#1e66f5", "#ea76cb", "#179299", "#5c5f77",
            "#acb0be", "#e7103f", "#46b02f", "#e49931", "#3878f6", "#ef95d7", "#19a1a8", "#6c6f85",
        ],
    },
    PaletteData {
        id: "cyberpunk",
        attribution: "port of Cyberpunk (MIT)",
        bg: "#332a57",
        fg: "#e5e5e5",
        ansi: [
            "#000000", "#ff7092", "#00fbac", "#fffa6a", "#00bfff", "#df95ff", "#86cbfe", "#ffffff",
            "#595959", "#ff8aa4", "#21f6bc", "#fff787", "#1bccfd", "#e6aefe", "#99d6fc", "#ffffff",
        ],
    },
    PaletteData {
        id: "nord",
        attribution: "port of Nord (MIT)",
        bg: "#2e3440",
        fg: "#d8dee9",
        ansi: [
            "#3b4252", "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#88c0d0", "#e5e9f0",
            "#596377", "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#8fbcbb", "#eceff4",
        ],
    },
    PaletteData {
        id: "kanagawa-lotus",
        attribution: "port of Kanagawa Lotus (MIT)",
        bg: "#f2ecbc",
        fg: "#545464",
        ansi: [
            "#1f1f28", "#c84053", "#6f894e", "#77713f", "#4d699b", "#b35b79", "#597b75", "#545464",
            "#8a8980", "#d7474b", "#6e915f", "#836f4a", "#6693bf", "#624c83", "#5e857a", "#43436c",
        ],
    },
    PaletteData {
        id: "neon",
        attribution: "port of Neon (MIT)",
        bg: "#14161a",
        fg: "#00fffc",
        ansi: [
            "#000000", "#ff3045", "#5ffa74", "#fffc7e", "#0f15d8", "#f924e7", "#00fffc", "#c7c7c7",
            "#686868", "#ff5a5a", "#75ff88", "#fffd96", "#3c40cb", "#f15be5", "#88fffe", "#ffffff",
        ],
    },
    PaletteData {
        id: "tokyo-night-night",
        attribution: "port of TokyoNight Night (Apache-2.0)",
        bg: "#1a1b26",
        fg: "#c0caf5",
        ansi: [
            "#15161e", "#f7768e", "#9ece6a", "#e0af68", "#7aa2f7", "#bb9af7", "#7dcfff", "#a9b1d6",
            "#414868", "#ff899d", "#9fe044", "#faba4a", "#8db0ff", "#c7a9ff", "#a4daff", "#c0caf5",
        ],
    },
    PaletteData {
        id: "tokyo-night-day",
        attribution: "port of TokyoNight Day (Apache-2.0)",
        bg: "#e1e2e7",
        fg: "#3760bf",
        ansi: [
            "#e9e9ed", "#f52a65", "#587539", "#8c6c3e", "#2e7de9", "#9854f1", "#007197", "#6172b0",
            "#a1a6c5", "#ff4774", "#5c8524", "#a27629", "#358aff", "#a463ff", "#007ea8", "#3760bf",
        ],
    },
    PaletteData {
        id: "everforest-light",
        attribution: "port of Everforest Light Med (MIT)",
        bg: "#efebd4",
        fg: "#5c6a72",
        ansi: [
            "#7a8478", "#e67e80", "#9ab373", "#c1a266", "#7fbbb3", "#d699b6", "#83c092", "#b2af9f",
            "#a6b0a0", "#f85552", "#8da101", "#dfa000", "#3a94c5", "#df69ba", "#35a77c", "#fffbef",
        ],
    },
    PaletteData {
        id: "solarized-dark",
        attribution: "port of iTerm2 Solarized Dark (MIT)",
        bg: "#002b36",
        fg: "#839496",
        ansi: [
            "#073642", "#dc322f", "#859900", "#b58900", "#268bd2", "#d33682", "#2aa198", "#eee8d5",
            "#335e69", "#cb4b16", "#586e75", "#657b83", "#839496", "#6c71c4", "#93a1a1", "#fdf6e3",
        ],
    },
    PaletteData {
        id: "one-dark",
        attribution: "port of Atom One Dark (MIT)",
        bg: "#21252b",
        fg: "#abb2bf",
        ansi: [
            "#21252b", "#e06c75", "#98c379", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#abb2bf",
            "#767676", "#e06c75", "#98c379", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#abb2bf",
        ],
    },
    PaletteData {
        id: "tron-legacy",
        attribution: "Tron Legacy fan palette (CC BY-NC-SA, credited; port MIT)",
        bg: "#0c141f",
        fg: "#a5e4f3",
        ansi: [
            "#0c141f", "#f58c4b", "#00ff00", "#ffe64d", "#6f15cb", "#cb15c9", "#6fc3df", "#e6ffff",
            "#29404e", "#df740c", "#9efe60", "#ffff00", "#7e5edc", "#cb15c9", "#a5e4f3", "#e6ffff",
        ],
    },
];
