//! The curated theme palettes (generated from the theme bench: `docs/archive/1-specification/02-research/data/theme-palettes.json`).
//! Each entry is (id, attribution, bg, fg, ansi0..ansi15); roles are derived by `Theme::from_palette`.

/// One curated palette: id, attribution, bg, fg, and the 16 ANSI colours.
#[derive(Debug, Clone, Copy)]
pub struct PaletteData {
    pub id: &'static str,
    pub attribution: &'static str,
    pub bg: &'static str,
    pub fg: &'static str,
    pub ansi: [&'static str; 16],
}

/// The four curated palettes added in M5.5b (catppuccin-mocha and gruvbox-dark are hand-tuned in `theme.rs`).
pub const CURATED: [PaletteData; 4] = [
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
        id: "tokyo-night-night",
        attribution: "port of Tokyo Night (Apache-2.0)",
        bg: "#1a1b26",
        fg: "#c0caf5",
        ansi: [
            "#15161e", "#f7768e", "#9ece6a", "#e0af68", "#7aa2f7", "#bb9af7", "#7dcfff", "#a9b1d6",
            "#414868", "#ff899d", "#9fe044", "#faba4a", "#8db0ff", "#c7a9ff", "#a4daff", "#c0caf5",
        ],
    },
    PaletteData {
        id: "rose-pine",
        attribution: "port of Rosé Pine (MIT)",
        bg: "#191724",
        fg: "#e0def4",
        ansi: [
            "#26233a", "#eb6f92", "#31748f", "#f6c177", "#9ccfd8", "#c4a7e7", "#ebbcba", "#e0def4",
            "#6e6a86", "#eb6f92", "#31748f", "#f6c177", "#9ccfd8", "#c4a7e7", "#ebbcba", "#e0def4",
        ],
    },
    PaletteData {
        id: "solarized-dark",
        attribution: "port of Solarized (MIT)",
        bg: "#002b36",
        fg: "#839496",
        ansi: [
            "#073642", "#dc322f", "#859900", "#b58900", "#268bd2", "#d33682", "#2aa198", "#eee8d5",
            "#335e69", "#cb4b16", "#586e75", "#657b83", "#839496", "#6c71c4", "#93a1a1", "#fdf6e3",
        ],
    },
];
