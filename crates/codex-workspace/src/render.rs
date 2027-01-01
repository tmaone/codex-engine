//! Drawing the workspace onto a ratatui `Frame` (§21.1–§21.9, §21.16–§21.18): bars with the view
//! strip, the pane grid, the dock (micro panes, metric widgets, floating panes), the scrim
//! compositor pass, and the overlays (find modal, jobs sheet, glyphs test, prompt).

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use crate::app::App;
use crate::depth::{Gradient, Layer, scrim_colors};
use crate::find::Section;
use crate::glyphs::{BorderToken, GlyphProfile, fold_ascii};
use crate::jobs::sheet_lines;
use crate::layout::{PaneId, PaneKind};
use crate::theme::{ColorDepth, Role};
use crate::views::ViewId;

impl App {
    /// Paint one frame.
    pub fn draw(&mut self, frame: &mut Frame) {
        self.area = frame.area();
        let area = frame.area();
        let profile = self.glyph_profile();
        let bars = self.bars_view();
        let style_text =
            Style::default().fg(crate::paint::role(&self.theme, Role::Text, self.depth));
        let style_muted =
            Style::default().fg(crate::paint::role(&self.theme, Role::Muted, self.depth));
        let style_accent =
            Style::default().fg(crate::paint::role(&self.theme, Role::Accent, self.depth));
        let style_border =
            Style::default().fg(crate::paint::role(&self.theme, Role::Border, self.depth));
        let style_focus = Style::default().fg(crate::paint::role(
            &self.theme,
            Role::BorderFocus,
            self.depth,
        ));
        let style_warn =
            Style::default().fg(crate::paint::role(&self.theme, Role::Warn, self.depth));
        self.hits.clear();

        // the two bars (they are never covered and never scrimmed: C34)
        let mut top_rows = 0u16;
        if area.height >= 12 {
            let strip_rect = Rect::new(area.x, area.y, area.width, 1);
            let strip = self.strip.strip_text(profile);
            let strip_width = strip.chars().count() as u16;
            let spans = self.strip_spans_style(profile, style_text, style_muted);
            frame.render_widget(Paragraph::new(Line::from(spans)), strip_rect);
            // the rest of the top bar follows the strip
            if let Some(top) = &bars.top
                && area.width > strip_width + 1
            {
                let rest = Rect::new(
                    area.x + strip_width + 1,
                    area.y,
                    area.width - strip_width - 1,
                    1,
                );
                frame.render_widget(Paragraph::new(top.as_str()).style(style_muted), rest);
            }
            for (digit, start, width) in self.strip.tab_spans(profile) {
                self.hits.push(
                    Rect::new(area.x + start, area.y, width, 1),
                    Layer::Bars,
                    0,
                    format!("view:{digit}"),
                );
            }
            self.hits.push(strip_rect, Layer::Bars, 0, "bar:top");
            top_rows = 1;
            // the top bar carries the §21.16.4 bar gradient (background only)
            let bar_gradient = Gradient::bar(&self.theme);
            let depth = self.depth;
            let buf = frame.buffer_mut();
            paint_gradient_row(buf, area.x, area.y, area.width, &bar_gradient, depth);
        }
        let bottom_rows = 1u16.min(area.height);
        let bottom_rect = Rect::new(
            area.x,
            area.y + area.height.saturating_sub(bottom_rows),
            area.width,
            bottom_rows,
        );
        frame.render_widget(
            Paragraph::new(bars.bottom.as_str()).style(style_text),
            bottom_rect,
        );
        self.hits.push(bottom_rect, Layer::Bars, 0, "bar:bottom");
        let grid = Rect::new(
            area.x,
            area.y + top_rows,
            area.width,
            area.height.saturating_sub(top_rows + bottom_rows),
        );

        // the active view: `work` is the pane grid; the other views draw their own body
        if self.strip.active == ViewId::Work {
            self.draw_grid(
                frame,
                grid,
                profile,
                style_text,
                style_muted,
                style_accent,
                style_border,
                style_focus,
                style_warn,
            );
        } else {
            self.draw_view_body(frame, grid, profile, style_text, style_border);
        }

        // self-contained dock widgets (micro panes, metric widgets); they sit in the `dock` layer
        self.draw_micro_dock(frame, grid, profile, style_border, style_muted);
        self.draw_metric_dock(frame, grid, profile, style_border, style_muted);

        // the depth compositor pass: job scrim, dock scrim, then the floats, then a modal scrim
        let theme_bg = self.theme.hex(Role::Bg).unwrap_or("#000000").to_string();
        let buf = frame.buffer_mut();
        let exclude: Vec<Rect> = self.unscrimmed_pane_rects(grid);
        if self.job_scrim_active(self.now) {
            scrim_region(
                buf,
                grid,
                &theme_bg,
                self.job_alpha(),
                self.depth,
                &exclude,
                &self.theme,
            );
        }
        let dock_floats = self
            .depth_state
            .floats
            .iter()
            .any(|float| float.layer == Layer::Dock);
        if dock_floats {
            let bars_hidden = Vec::new();
            scrim_region(
                buf,
                grid,
                &theme_bg,
                Layer::Dock.scrim_alpha().unwrap_or(0.35),
                self.depth,
                &bars_hidden,
                &self.theme,
            );
        }
        // the dock floats, lowest z first
        for (id, rect) in self.depth_state.layout_layer(Layer::Dock, grid) {
            let (title, body, layer, z) =
                match self.depth_state.floats.iter().find(|float| float.id == id) {
                    Some(float) => (
                        float.title.clone(),
                        float.body.clone(),
                        float.layer,
                        float.z,
                    ),
                    None => continue,
                };
            let title = if profile == GlyphProfile::Ascii {
                fold_ascii(&title)
            } else {
                title
            };
            let block = Block::default()
                .borders(Borders::ALL)
                .border_set(BorderToken::Notify.set(profile))
                .border_style(style_border)
                .title(Span::styled(format!(" {title} "), style_accent));
            let inner = block.inner(rect);
            frame.render_widget(Clear, rect);
            frame.render_widget(block, rect);
            let lines: Vec<String> = body
                .iter()
                .take(usize::from(inner.height))
                .map(|line| {
                    if profile == GlyphProfile::Ascii {
                        fold_ascii(line)
                    } else {
                        line.clone()
                    }
                })
                .collect();
            frame.render_widget(Paragraph::new(lines.join("\n")), inner);
            self.hits.push(rect, layer, z, format!("float:{id}"));
        }

        // a modal layer scrims everything below at 0.55, then paints itself
        let modal_open = self.find.open || self.sheet_open || self.glyph_test.is_some();
        if modal_open {
            let none: Vec<Rect> = Vec::new();
            let buf = frame.buffer_mut();
            scrim_region(
                buf,
                grid,
                &theme_bg,
                Layer::Modal.scrim_alpha().unwrap_or(0.55),
                self.depth,
                &none,
                &self.theme,
            );
        }
        if self.find.open {
            self.draw_find(
                frame,
                area,
                style_text,
                style_muted,
                style_accent,
                style_border,
            );
        }
        if self.sheet_open {
            let width = area.width.saturating_sub(8).clamp(20, 100);
            let height = (self.jobs.len() as u16 + 3)
                .max(5)
                .min(area.height.saturating_sub(2));
            let rect = centered(area, width, height);
            let block = Block::default()
                .borders(Borders::ALL)
                .border_set(BorderToken::Modal.set(profile))
                .border_style(style_focus)
                .title(" jobs ");
            let inner = block.inner(rect);
            frame.render_widget(Clear, rect);
            frame.render_widget(block, rect);
            let rows = sheet_lines(&self.jobs);
            let lines: Vec<Line> = rows
                .iter()
                .enumerate()
                .map(|(index, line)| {
                    let line = if profile == GlyphProfile::Ascii {
                        fold_ascii(line)
                    } else {
                        line.clone()
                    };
                    let style = if self.sheet_selected == Some(index) {
                        style_accent
                    } else {
                        style_text
                    };
                    Line::from(Span::styled(line, style))
                })
                .collect();
            frame.render_widget(Paragraph::new(lines), inner);
            self.hits.push(rect, Layer::Modal, 0, "modal:jobs");
            for index in 0..rows.len().min(usize::from(inner.height)) {
                self.hits.push(
                    Rect::new(inner.x, inner.y + index as u16, inner.width, 1),
                    Layer::Modal,
                    1,
                    format!("modal:jobs:{index}"),
                );
            }
            let gradient = Gradient::modal_header(&self.theme);
            let depth = self.depth;
            let buf = frame.buffer_mut();
            paint_gradient_row(buf, rect.x, rect.y, rect.width, &gradient, depth);
        }
        if let Some(test) = &self.glyph_test {
            let width = 60.min(area.width.saturating_sub(2)).max(24);
            let height = (test.rows.len() as u16 + 5 + test.missing.len() as u16)
                .min(area.height.saturating_sub(2));
            let rect = centered(area, width, height);
            let block = Block::default()
                .borders(Borders::ALL)
                .border_set(BorderToken::Modal.set(profile))
                .border_style(style_focus)
                .title(format!(" glyphs test · {} ", test.proposed.name()));
            let inner = block.inner(rect);
            frame.render_widget(Clear, rect);
            frame.render_widget(block, rect);
            let mut lines: Vec<Line> = Vec::new();
            for row in test
                .rows
                .iter()
                .take(usize::from(inner.height).saturating_sub(2))
            {
                lines.push(Line::from(Span::styled(
                    format!(
                        "{:<10} {}    (ascii: {})",
                        row.meaning, row.glyph, row.ascii
                    ),
                    style_text,
                )));
            }
            for line in test.missing_lines() {
                lines.push(Line::from(Span::styled(format!("  {line}"), style_warn)));
            }
            lines.push(Line::from(Span::styled(test.question(), style_muted)));
            frame.render_widget(Paragraph::new(lines), inner);
            self.hits.push(rect, Layer::Modal, 0, "modal:glyphs");
            let gradient = Gradient::modal_header(&self.theme);
            let depth = self.depth;
            let buf = frame.buffer_mut();
            paint_gradient_row(buf, rect.x, rect.y, rect.width, &gradient, depth);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_grid(
        &mut self,
        frame: &mut Frame,
        grid: Rect,
        profile: GlyphProfile,
        style_text: Style,
        style_muted: Style,
        style_accent: Style,
        style_border: Style,
        style_focus: Style,
        style_warn: Style,
    ) {
        for (id, rect) in self.workspace.rects(grid) {
            let focused = id == self.workspace.focus();
            let pane = self.workspace.pane(id);
            let kind = pane.map(|pane| pane.kind).unwrap_or(PaneKind::Native);
            let title = pane
                .map(|pane| pane.tabs.active_title().to_string())
                .unwrap_or_default();
            let marker = if focused { profile.focus() } else { " " };
            let mut border = if focused { style_focus } else { style_border };
            if self.workspace.flash == Some(id) {
                border = style_warn;
            }
            let header = format!("{marker} {title} ");
            let border_set = if focused {
                BorderToken::Focus.set(profile)
            } else {
                BorderToken::Widget.set(profile)
            };
            let block = Block::default()
                .borders(Borders::ALL)
                .border_set(border_set)
                .border_style(border)
                .title(Span::styled(
                    header.clone(),
                    if focused { style_accent } else { style_muted },
                ));
            let inner = block.inner(rect);
            frame.render_widget(block, rect);
            let lines: Vec<Line> = match kind {
                PaneKind::Prompt => {
                    let mut lines = Vec::new();
                    if let Some(prefix) = self.cursor.prompt_prefix(profile, &self.home) {
                        lines.push(Line::from(Span::styled(prefix, style_accent)));
                    }
                    if let Some(counter) = self.prompt.counter() {
                        lines.push(Line::from(Span::styled(counter, style_muted)));
                    }
                    let ghost: String = self.prompt.ghost.clone().unwrap_or_default();
                    let typed: String = self.prompt.input.clone();
                    lines.push(Line::from(vec![
                        Span::styled(format!("{} {typed}", profile.input()), style_text),
                        Span::styled(ghost, style_muted.add_modifier(Modifier::DIM)),
                    ]));
                    for row in self.prompt.popup_rows() {
                        lines.push(Line::from(Span::styled(row, style_muted)));
                    }
                    if self.prompt.popup_open
                        && let Some(evidence) = &self.prompt.popup_evidence
                        && !evidence.is_empty()
                    {
                        lines.push(Line::from(Span::styled(
                            format!("  {evidence}"),
                            style_muted,
                        )));
                    }
                    lines
                }
                _ => self
                    .pane_bodies
                    .get(&id)
                    .map(|body| {
                        body.iter()
                            .take(usize::from(inner.height))
                            .cloned()
                            .map(|line| Line::from(Span::styled(line, style_text)))
                            .collect()
                    })
                    .unwrap_or_default(),
            };
            frame.render_widget(Paragraph::new(lines), inner);
            if focused {
                // the focused pane's title tab carries the focus gradient (§21.16.4)
                let tab_width = (header.chars().count() as u16).min(rect.width);
                let gradient = Gradient::focus_tab(&self.theme);
                let depth = self.depth;
                let buf = frame.buffer_mut();
                paint_gradient_row(buf, rect.x, rect.y, tab_width, &gradient, depth);
            }
            if id == self.workspace.focus() && self.locked {
                let lock_rect = Rect::new(inner.x, inner.y, inner.width.min(6), 1);
                frame.render_widget(Paragraph::new("LOCK").style(style_warn), lock_rect);
            }
            self.hits.push(rect, Layer::Grid, 0, format!("pane:{id}"));
            self.hits
                .push(rect, Layer::Grid, 1, format!("pane-area:{id}"));
        }
    }

    fn draw_view_body(
        &mut self,
        frame: &mut Frame,
        grid: Rect,
        profile: GlyphProfile,
        style_text: Style,
        style_border: Style,
    ) {
        let view = self.strip.active;
        let block = Block::default()
            .borders(Borders::ALL)
            .border_set(BorderToken::Widget.set(profile))
            .border_style(style_border)
            .title(format!(" {view} ", view = view.name()));
        let inner = block.inner(grid);
        frame.render_widget(block, grid);
        let body = if view == ViewId::Planes {
            let width = usize::from(inner.width);
            self.plan.view_lines(width)
        } else {
            self.view_bodies.get(&view).cloned().unwrap_or_default()
        };
        let offset = self.view_scroll.get(&view).copied().unwrap_or(0);
        let lines: Vec<Line> = body
            .iter()
            .skip(offset)
            .take(usize::from(inner.height))
            .map(|line| {
                let line = if profile == GlyphProfile::Ascii {
                    fold_ascii(line)
                } else {
                    line.clone()
                };
                Line::from(Span::styled(line, style_text))
            })
            .collect();
        frame.render_widget(Paragraph::new(lines), inner);
        self.hits
            .push(grid, Layer::Grid, 0, format!("view:{}", view.name()));
    }

    fn draw_micro_dock(
        &mut self,
        frame: &mut Frame,
        grid: Rect,
        profile: GlyphProfile,
        style_border: Style,
        style_muted: Style,
    ) {
        let mut dock_bottom = grid.y + grid.height;
        for pane in self.micro.panes.iter().rev().take(3) {
            let width = (grid.width * 2 / 5).max(24).min(grid.width);
            let height = (pane.body.lines().count() as u16 + 2)
                .max(4)
                .min(grid.height / 2);
            if dock_bottom < grid.y + height {
                break;
            }
            let rect = Rect::new(
                grid.x + grid.width - width,
                dock_bottom - height,
                width,
                height,
            );
            let title = if pane.partial {
                format!("{} · partial", pane.title)
            } else {
                pane.title.clone()
            };
            let title = if profile == GlyphProfile::Ascii {
                fold_ascii(&title)
            } else {
                title
            };
            let body_text = if profile == GlyphProfile::Ascii {
                fold_ascii(&pane.body)
            } else {
                pane.body.clone()
            };
            let block = Block::default()
                .borders(Borders::ALL)
                .border_set(BorderToken::Notify.set(profile))
                .border_style(style_border)
                .title(Span::styled(title, style_muted));
            let inner = block.inner(rect);
            frame.render_widget(Clear, rect);
            frame.render_widget(block, rect);
            frame.render_widget(Paragraph::new(body_text.as_str()), inner);
            dock_bottom = rect.y;
        }
    }

    fn draw_metric_dock(
        &mut self,
        frame: &mut Frame,
        grid: Rect,
        profile: GlyphProfile,
        style_border: Style,
        style_muted: Style,
    ) {
        if self.metrics.widgets.is_empty() {
            return;
        }
        let dock_width = if grid.width <= 100 {
            grid.width
        } else {
            20.min(grid.width)
        };
        let mut dock_bottom = grid.y + grid.height;
        for widget in self.metrics.widgets.iter().rev() {
            let body = widget.lines(usize::from(dock_width), profile);
            let height = (body.len() as u16 + 2).min(dock_bottom.saturating_sub(grid.y));
            if height < 3 {
                break;
            }
            let rect = Rect::new(
                grid.x + grid.width - dock_width,
                dock_bottom - height,
                dock_width,
                height,
            );
            let block = Block::default()
                .borders(Borders::ALL)
                .border_set(BorderToken::Notify.set(profile))
                .border_style(style_border)
                .title(Span::styled(widget.header_for(profile), style_muted));
            let inner = block.inner(rect);
            frame.render_widget(Clear, rect);
            frame.render_widget(block, rect);
            let lines: Vec<Line> = body
                .iter()
                .take(usize::from(inner.height))
                .map(|line| Line::from(Span::styled(line.clone(), style_muted)))
                .collect();
            frame.render_widget(Paragraph::new(lines), inner);
            dock_bottom = rect.y;
        }
    }

    /// The pane rects a job scrim never dims: the prompt/echo pane and hosted panes (§21.16.3).
    fn unscrimmed_pane_rects(&self, grid: Rect) -> Vec<Rect> {
        let mut out = Vec::new();
        for (id, rect) in self.workspace.rects(grid) {
            if let Some(pane) = self.workspace.pane(id)
                && matches!(pane.kind, PaneKind::Prompt | PaneKind::Host)
            {
                out.push(rect);
            }
        }
        out
    }

    /// The style spans of the tab strip: fill, weight and a glyph mark the active tab, never
    /// colour alone (§21.16.5).
    fn strip_spans_style(
        &self,
        profile: GlyphProfile,
        style_text: Style,
        style_muted: Style,
    ) -> Vec<Span<'static>> {
        let inactive = match self.depth {
            ColorDepth::TrueColor | ColorDepth::Ansi256 => {
                let bg = self.theme.hex(Role::Bg).unwrap_or("#000000");
                let hex = self.theme.hex(Role::Text).unwrap_or("#ffffff");
                match crate::palette::blend_hex(hex, bg, 0.5).and_then(|out| {
                    let (r, g, b) = crate::theme::hex_to_rgb(&out)?;
                    Some((r, g, b))
                }) {
                    Some((r, g, b)) if self.depth == ColorDepth::TrueColor => {
                        Style::default().fg(ratatui::style::Color::Rgb(r, g, b))
                    }
                    _ => style_text,
                }
            }
            _ => style_text,
        };
        let active_style = Style::default()
            .fg(crate::paint::role(&self.theme, Role::Text, self.depth))
            .bg(crate::paint::role(&self.theme, Role::Selection, self.depth))
            .add_modifier(Modifier::BOLD);
        let mut spans: Vec<Span<'static>> = Vec::new();
        for (index, tab) in self.strip.tabs(profile).iter().enumerate() {
            if index > 0 {
                spans.push(Span::styled("   ", style_muted));
            }
            let text = if tab.active {
                format!("{} {} {}", tab.glyph, tab.digit, tab.label)
            } else {
                format!("{} {}", tab.digit, tab.label)
            };
            spans.push(Span::styled(
                text,
                if tab.active { active_style } else { inactive },
            ));
        }
        spans
    }

    fn draw_find(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        style_text: Style,
        style_muted: Style,
        style_accent: Style,
        style_border: Style,
    ) {
        let profile = self.glyph_profile();
        let width = (area.width * 4 / 5).max(40).min(area.width);
        let height = (area.height * 4 / 5).max(10).min(area.height);
        let rect = centered(area, width, height);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_set(BorderToken::Modal.set(profile))
            .border_style(style_border)
            .title(" find ");
        let inner = block.inner(rect);
        frame.render_widget(Clear, rect);
        frame.render_widget(block, rect);
        let rows = self.find.rows(&self.find_items);
        let sections = [
            Section::Executables,
            Section::Configs,
            Section::PathsFiles,
            Section::Sessions,
        ];
        let col_width = inner.width / 4;
        self.hits.push(rect, Layer::Modal, 0, "modal:find");
        for (index, section) in sections.iter().enumerate() {
            let x = inner.x + col_width * index as u16;
            let cell = Rect::new(
                x,
                inner.y + 2,
                col_width.saturating_sub(1),
                inner.height.saturating_sub(4),
            );
            let mut lines: Vec<Line> = Vec::new();
            lines.push(Line::from(Span::styled(
                section.title(),
                if *section == self.find.active {
                    style_accent
                } else {
                    style_muted
                },
            )));
            if let Some((_, section_rows)) = rows.iter().find(|(s, _)| s == section) {
                for (row_index, row) in section_rows
                    .iter()
                    .take(usize::from(cell.height).saturating_sub(1))
                    .enumerate()
                {
                    let marker = if *section == self.find.active && row_index == self.find.cursor {
                        profile.select()
                    } else {
                        " "
                    };
                    let row_text = if profile == GlyphProfile::Ascii {
                        fold_ascii(&format!("{marker} {} {}", row.title, row.detail))
                    } else {
                        format!("{marker} {} {}", row.title, row.detail)
                    };
                    lines.push(Line::from(Span::styled(
                        row_text,
                        if *section == self.find.active && row_index == self.find.cursor {
                            style_accent
                        } else {
                            style_text
                        },
                    )));
                    // the row's click region: a click focuses the clicked item in its section
                    self.hits.push(
                        Rect::new(cell.x, cell.y + 1 + row_index as u16, cell.width, 1),
                        Layer::Modal,
                        1,
                        format!("modal:find:{}:{row_index}", section.id()),
                    );
                }
            }
            frame.render_widget(Paragraph::new(lines), cell);
        }
        let query_line = format!("> {}   {}", self.find.query, self.find.prefix());
        frame.render_widget(
            Paragraph::new(query_line).style(style_text),
            Rect::new(inner.x, inner.y, inner.width, 1),
        );
        let footer = self.find.footer();
        let footer = if profile == GlyphProfile::Ascii {
            fold_ascii(&footer)
        } else {
            footer
        };
        frame.render_widget(
            Paragraph::new(footer).style(style_muted),
            Rect::new(
                inner.x,
                inner.y + inner.height.saturating_sub(1),
                inner.width,
                1,
            ),
        );
        // the modal's header row carries the §21.16.4 modal-header gradient
        let gradient = Gradient::modal_header(&self.theme);
        let depth = self.depth;
        let buf = frame.buffer_mut();
        paint_gradient_row(buf, rect.x, rect.y, rect.width, &gradient, depth);
    }
}

/// Paint a surface gradient (§21.16.4) across one row: the background only, never the glyphs or
/// the foregrounds. A flat pair (ΔE < 8) or a degraded depth paints nothing.
fn paint_gradient_row(
    buf: &mut Buffer,
    x: u16,
    y: u16,
    width: u16,
    gradient: &Gradient,
    depth: ColorDepth,
) {
    if !gradient.computed_at(depth) || width == 0 {
        return;
    }
    let area = buf.area;
    for index in 0..usize::from(width) {
        let cx = x + index as u16;
        if cx >= area.x + area.width || y >= area.y + area.height || y < area.y {
            break;
        }
        let Some(color) = gradient.cell(index, usize::from(width), depth) else {
            continue;
        };
        if let Some(cell) = buf.cell_mut(ratatui::layout::Position::new(cx, y)) {
            cell.bg = color;
        }
    }
}

/// Blend every cell of `rect` toward `theme_bg` by `alpha`, skipping `exclude`. In 16-colour and
/// monochrome depth the scrim is the theme-declared dim set instead of arithmetic on the user's
/// palette slots (§21.16.2).
fn scrim_region(
    buf: &mut Buffer,
    rect: Rect,
    theme_bg: &str,
    alpha: f32,
    depth: ColorDepth,
    exclude: &[Rect],
    theme: &crate::theme::Theme,
) {
    let area = buf.area;
    for y in rect.y..rect.y + rect.height {
        for x in rect.x..rect.x + rect.width {
            if exclude.iter().any(|hole| {
                x >= hole.x && y >= hole.y && x < hole.x + hole.width && y < hole.y + hole.height
            }) {
                continue;
            }
            if x >= area.x + area.width || y >= area.y + area.height {
                continue;
            }
            let Some(cell) = buf.cell_mut(ratatui::layout::Position::new(x, y)) else {
                continue;
            };
            match depth {
                ColorDepth::TrueColor | ColorDepth::Ansi256 => {
                    let (fg, bg) = scrim_colors(cell.fg, cell.bg, theme_bg, alpha, depth);
                    cell.fg = fg;
                    cell.bg = bg;
                }
                ColorDepth::Ansi16 | ColorDepth::Mono => {
                    // the dim set: body text drops to `muted`, borders to `bg`; no palette arithmetic
                    let text = crate::paint::role(theme, Role::Text, depth);
                    let muted = crate::paint::role(theme, Role::Muted, depth);
                    let border = crate::paint::role(theme, Role::Border, depth);
                    let bg = crate::paint::role(theme, Role::Bg, depth);
                    if cell.fg == text {
                        cell.fg = muted;
                    } else if cell.fg == border {
                        cell.fg = bg;
                    }
                }
            }
        }
    }
}

/// A rectangle of `width`×`height` centred in `area`.
pub fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    Rect::new(x, y, width.min(area.width), height.min(area.height))
}

/// The pane ids of a workspace in reading order (helper for callers).
pub fn pane_ids(app: &App) -> Vec<PaneId> {
    app.workspace.order()
}
