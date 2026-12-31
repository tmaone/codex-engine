//! Palette arithmetic and terminal-palette derivation (§21.8, §21.16.4, §21.18.2–§21.18.3):
//! hex blending, WCAG clamping, CIE76 ΔE for the gradient threshold, OSC 4/10/11 parsing, and the
//! role derivation shared by the curated palettes and `theme = terminal`.

use std::collections::BTreeMap;

use crate::theme::{
    ColorDepth, Role, Theme, contrast_ratio, hex_to_rgb, luminance, rgb_to_ansi256,
};

/// Blend `fg` toward `bg` by `alpha` (`c' = round(c + (bg − c)·α)`, §21.16.2), as `#rrggbb`.
pub fn blend_hex(fg: &str, bg: &str, alpha: f32) -> Option<String> {
    let (r1, g1, b1) = hex_to_rgb(fg)?;
    let (r2, g2, b2) = hex_to_rgb(bg)?;
    let mix = |a: u8, b: u8| -> u8 {
        let value = f32::from(a) + (f32::from(b) - f32::from(a)) * alpha;
        value.round().clamp(0.0, 255.0) as u8
    };
    Some(format!(
        "#{:02x}{:02x}{:02x}",
        mix(r1, r2),
        mix(g1, g2),
        mix(b1, b2)
    ))
}

/// Move `fg` away from `bg` (toward white on a dark background, toward black on a light one) until
/// it reaches `min_ratio:1` — the WCAG clamp (§21.18.3 "clamped, not shipped failing").
pub fn clamp_hex(fg: &str, bg: &str, min_ratio: f64) -> Option<String> {
    let fg_rgb = hex_to_rgb(fg)?;
    let bg_rgb = hex_to_rgb(bg)?;
    if contrast_ratio(fg_rgb, bg_rgb) >= min_ratio {
        return Some(fg.to_ascii_lowercase());
    }
    let target = if luminance(bg_rgb) < 0.5 {
        (255u8, 255u8, 255u8)
    } else {
        (0u8, 0u8, 0u8)
    };
    let towards = |alpha: f32| -> (u8, u8, u8) {
        let mix = |a: u8, b: u8| -> u8 {
            (f32::from(a) + (f32::from(b) - f32::from(a)) * alpha)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        (
            mix(fg_rgb.0, target.0),
            mix(fg_rgb.1, target.1),
            mix(fg_rgb.2, target.2),
        )
    };
    // binary search the smallest alpha that passes
    let mut low = 0.0f32;
    let mut high = 1.0f32;
    if contrast_ratio(towards(1.0), bg_rgb) < min_ratio {
        // even pure white/black cannot pass (mid-grey background): take the far end
        let (r, g, b) = towards(1.0);
        return Some(format!("#{r:02x}{g:02x}{b:02x}"));
    }
    for _ in 0..24 {
        let mid = (low + high) / 2.0;
        if contrast_ratio(towards(mid), bg_rgb) >= min_ratio {
            high = mid;
        } else {
            low = mid;
        }
    }
    let (r, g, b) = towards(high);
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

/// Clamp a role's colour against several backgrounds (the body roles must pass on both `bg` and
/// `panel`).
pub fn clamp_against(fg: &str, backgrounds: &[&str], min_ratio: f64) -> Option<String> {
    let mut current = fg.to_string();
    for bg in backgrounds {
        current = clamp_hex(&current, bg, min_ratio)?;
    }
    Some(current)
}

/// CIE76 ΔE between two hex colours (the gradient threshold, §21.16.4: a stop pair with ΔE < 8
/// renders flat).
pub fn delta_e(a: &str, b: &str) -> Option<f64> {
    let (r1, g1, b1) = hex_to_rgb(a)?;
    let (r2, g2, b2) = hex_to_rgb(b)?;
    let lab1 = to_lab(r1, g1, b1);
    let lab2 = to_lab(r2, g2, b2);
    let dl = lab1.0 - lab2.0;
    let da = lab1.1 - lab2.1;
    let db = lab1.2 - lab2.2;
    Some((dl * dl + da * da + db * db).sqrt())
}

fn to_lab(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let linear = |value: u8| -> f64 {
        let c = f64::from(value) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let (rl, gl, bl) = (linear(r), linear(g), linear(b));
    let x = (rl * 0.4124 + gl * 0.3576 + bl * 0.1805) / 0.95047;
    let y = rl * 0.2126 + gl * 0.7152 + bl * 0.0722;
    let z = (rl * 0.0193 + gl * 0.1192 + bl * 0.9505) / 1.08883;
    let f = |t: f64| -> f64 {
        if t > 0.008856 {
            t.powf(1.0 / 3.0)
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    (
        116.0 * f(y) - 16.0,
        500.0 * (f(x) - f(y)),
        200.0 * (f(y) - f(z)),
    )
}

/// The terminal's palette as answered by OSC 10 (`fg`), OSC 11 (`bg`) and OSC 4;0..15 (the 16
/// colours), or read from the terminal's config (§21.18.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalPalette {
    pub bg: String,
    pub fg: String,
    pub ansi: [String; 16],
}

/// Parse one OSC colour reply payload: `rgb:1e1e/1e1e/2e2e`, `rgb:1e/1e/2e` or `#1e1e2e`.
pub fn parse_osc_color(payload: &str) -> Option<String> {
    let text = payload
        .trim()
        .trim_end_matches('\x07')
        .trim_end_matches("\x1b\\");
    let text = text.rsplit(';').next().unwrap_or(text).trim();
    if let Some(hex) = text.strip_prefix('#')
        && hex.len() >= 6
        && let Ok(r) = u8::from_str_radix(&hex[0..2], 16)
        && let Ok(g) = u8::from_str_radix(&hex[2..4], 16)
        && let Ok(b) = u8::from_str_radix(&hex[4..6], 16)
    {
        return Some(format!("#{r:02x}{g:02x}{b:02x}"));
    }
    let body = text.strip_prefix("rgb:")?;
    let parts: Vec<&str> = body.split('/').collect();
    if parts.len() != 3 {
        return None;
    }
    let channel = |part: &str| -> Option<u8> {
        match part.len() {
            2 => u8::from_str_radix(part, 16).ok(),
            4 => u8::from_str_radix(&part[0..2], 16).ok(),
            _ => None,
        }
    };
    Some(format!(
        "#{:02x}{:02x}{:02x}",
        channel(parts[0])?,
        channel(parts[1])?,
        channel(parts[2])?
    ))
}

/// The parsed replies of a terminal session: OSC 10/11 colours and the OSC 4 palette entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OscReplies {
    pub fg: Option<String>,
    pub bg: Option<String>,
    pub colors: BTreeMap<u8, String>,
}

impl OscReplies {
    /// Complete a palette when fg, bg and at least the 8 base colours answered.
    pub fn to_palette(&self) -> Option<TerminalPalette> {
        let bg = self.bg.clone()?;
        let fg = self.fg.clone()?;
        let mut ansi = [
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ];
        for index in 0..16u8 {
            match self.colors.get(&index) {
                Some(color) => ansi[usize::from(index)] = color.clone(),
                None if index < 8 => return None,
                None => ansi[usize::from(index)] = ansi[usize::from(index - 8)].clone(),
            }
        }
        Some(TerminalPalette { bg, fg, ansi })
    }
}

/// Parse a blob of terminal output or a captured session for OSC colour replies:
/// `ESC ] 11 ; rgb:… BEL` (or ST-terminated) for bg, `10` for fg, `4;n;…` for palette entries.
pub fn parse_osc_replies(text: &str) -> OscReplies {
    let mut replies = OscReplies::default();
    let bytes = text.as_bytes();
    let mut index = 0usize;
    while index + 2 < bytes.len() {
        if bytes[index] == 0x1b && bytes[index + 1] == b']' {
            let start = index + 2;
            let mut end = start;
            while end < bytes.len()
                && bytes[end] != 0x07
                && !(bytes[end] == 0x1b && end + 1 < bytes.len() && bytes[end + 1] == b'\\')
            {
                end += 1;
            }
            let payload = String::from_utf8_lossy(&bytes[start..end]).to_string();
            let mut fields = payload.split(';');
            if let Some(code) = fields.next() {
                let rest: Vec<&str> = fields.collect();
                match code {
                    "10" if !rest.is_empty() => {
                        if let Some(color) = parse_osc_color(rest.join(";").as_str()) {
                            replies.fg = Some(color);
                        }
                    }
                    "11" if !rest.is_empty() => {
                        if let Some(color) = parse_osc_color(rest.join(";").as_str()) {
                            replies.bg = Some(color);
                        }
                    }
                    "4" if rest.len() >= 2 => {
                        if let (Ok(slot), Some(color)) =
                            (rest[0].parse::<u8>(), parse_osc_color(rest[1]))
                            && slot < 16
                        {
                            replies.colors.insert(slot, color);
                        }
                    }
                    _ => {}
                }
            }
            index = end;
        }
        index += 1;
    }
    replies
}

/// The standard 16-colour role map shared by the derived themes.
pub fn derived_role16() -> Vec<(Role, u8)> {
    vec![
        (Role::Bg, 0),
        (Role::Panel, 0),
        (Role::Border, 8),
        (Role::BorderFocus, 12),
        (Role::Text, 15),
        (Role::Muted, 8),
        (Role::Accent, 12),
        (Role::Ok, 10),
        (Role::Warn, 11),
        (Role::Err, 9),
        (Role::Info, 14),
        (Role::Selection, 8),
        (Role::Cursor, 15),
    ]
}

/// Derive a theme's semantic roles from a 16-colour palette (§21.8, §21.18.3):
/// `text` = fg, `panel` = bg with 6 % fg, `accent`/`border_focus` = ANSI 4, `ok` = 2, `warn` = 3,
/// `err` = 1, `info` = 6, `border` = 8, `selection` = 8, `cursor` = fg; every body role is clamped
/// to WCAG AA (4.5:1 on both `bg` and `panel`), borders to 3:1, and `muted` is derived (fg
/// blended 30 % toward bg, then clamped) so it is never copied from a failing comment colour.
pub fn theme_from_palette(
    name: &str,
    attribution: &str,
    bg: &str,
    fg: &str,
    ansi: &[&str; 16],
) -> Theme {
    let panel = blend_hex(bg, fg, 0.06).unwrap_or_else(|| bg.to_string());
    let bodies = [bg, panel.as_str()];
    let clamp_body =
        |hex: &str| clamp_against(hex, &bodies, 4.5).unwrap_or_else(|| hex.to_string());
    let text = clamp_body(fg);
    let muted_raw = blend_hex(&text, bg, 0.30).unwrap_or_else(|| text.clone());
    let muted = clamp_body(&muted_raw);
    let accent = clamp_body(ansi[4]);
    let ok = clamp_body(ansi[2]);
    let warn = clamp_body(ansi[3]);
    let err = clamp_body(ansi[1]);
    let info = clamp_body(ansi[6]);
    let border = clamp_hex(ansi[8], bg, 3.0).unwrap_or_else(|| ansi[8].to_string());
    let border_focus = clamp_hex(ansi[4], bg, 3.0).unwrap_or_else(|| accent.clone());
    let selection = ansi[8].to_string();
    let cursor = text.clone();
    let colors: Vec<(Role, String)> = vec![
        (Role::Bg, bg.to_string()),
        (Role::Panel, panel),
        (Role::Border, border),
        (Role::BorderFocus, border_focus),
        (Role::Text, text),
        (Role::Muted, muted),
        (Role::Accent, accent),
        (Role::Ok, ok),
        (Role::Warn, warn),
        (Role::Err, err),
        (Role::Info, info),
        (Role::Selection, selection),
        (Role::Cursor, cursor),
    ];
    let pairs: Vec<(Role, &str)> = colors
        .iter()
        .map(|(role, hex)| (*role, hex.as_str()))
        .collect();
    Theme::new(name, attribution, &pairs, &derived_role16())
}

/// `theme = terminal` from a read palette: the same derivation with the terminal's own colours
/// and the name `terminal` (a derived terminal theme carries real colours; without a palette the
/// plain `terminal` theme resets every role to the terminal's defaults).
pub fn theme_from_terminal(palette: &TerminalPalette) -> Theme {
    let ansi_refs: [&str; 16] = std::array::from_fn(|index| palette.ansi[index].as_str());
    theme_from_palette(
        "terminal",
        "derived from the terminal's own palette",
        &palette.bg,
        &palette.fg,
        &ansi_refs,
    )
}

/// Whether a depth can carry real colour (`truecolor`/`256`).
pub fn depth_has_color(depth: ColorDepth) -> bool {
    matches!(depth, ColorDepth::TrueColor | ColorDepth::Ansi256)
}

/// Quantise a hex colour for 256-colour terminals.
pub fn quantise_256(hex: &str) -> Option<u8> {
    let (r, g, b) = hex_to_rgb(hex)?;
    Some(rgb_to_ansi256(r, g, b))
}
