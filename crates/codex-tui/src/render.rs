//! Drawing the workspace onto a ratatui `Frame` (§21.1–§21.9): bars, the pane grid with borders
//! and focus glyph, micro-pane dock, and the overlays (find modal, jobs sheet, prompt).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use crate::app::App;
use crate::find::Section;
use crate::glyphs::{BorderToken, GlyphProfile, fold_ascii};
use crate::jobs::sheet_lines;
use crate::layout::{PaneId, PaneKind};
use crate::theme::Role;

impl App {
    /// Paint one frame.
    pub fn draw(&mut self, frame: &mut Frame) {
        self.area = frame.area();
        let area = frame.area();
        let profile = GlyphProfile::from_ascii(self.theme.ascii_glyphs);
        let bars = self.bars_view();
        let style_text = Style::default().fg(self.theme.color(Role::Text, self.depth));
        let style_muted = Style::default().fg(self.theme.color(Role::Muted, self.depth));
        let style_accent = Style::default().fg(self.theme.color(Role::Accent, self.depth));
        let style_border = Style::default().fg(self.theme.color(Role::Border, self.depth));
        let style_focus = Style::default().fg(self.theme.color(Role::BorderFocus, self.depth));
        let style_warn = Style::default().fg(self.theme.color(Role::Warn, self.depth));

        // the bars
        let mut top_rows = 0u16;
        if let Some(top) = &bars.top
            && area.height >= 12
        {
            let rect = Rect::new(area.x, area.y, area.width, 1);
            frame.render_widget(Paragraph::new(top.as_str()).style(style_muted), rect);
            top_rows = 1;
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
        let grid = Rect::new(
            area.x,
            area.y + top_rows,
            area.width,
            area.height.saturating_sub(top_rows + bottom_rows),
        );

        // the pane grid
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
                    header,
                    if focused { style_accent } else { style_muted },
                ));
            let inner = block.inner(rect);
            frame.render_widget(block, rect);
            let lines: Vec<Line> = match kind {
                PaneKind::Prompt => {
                    let mut lines = Vec::new();
                    if let Some(counter) = self.prompt.counter() {
                        lines.push(Line::from(Span::styled(counter, style_muted)));
                    }
                    let typed_len = self.prompt.input.chars().count();
                    let ghost: String = self.prompt.ghost.clone().unwrap_or_default();
                    let typed: String = self.prompt.input.clone();
                    lines.push(Line::from(vec![
                        Span::styled(format!("{} {typed}", profile.input()), style_text),
                        Span::styled(ghost, style_muted.add_modifier(Modifier::DIM)),
                    ]));
                    let _ = typed_len;
                    for row in self.prompt.popup_rows() {
                        lines.push(Line::from(Span::styled(row, style_muted)));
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
                            .map(|line| Line::from(Span::raw(line)))
                            .collect()
                    })
                    .unwrap_or_default(),
            };
            frame.render_widget(Paragraph::new(lines), inner);
            if id == self.workspace.focus() && self.locked {
                let lock_rect = Rect::new(inner.x, inner.y, inner.width.min(6), 1);
                frame.render_widget(Paragraph::new("LOCK").style(style_warn), lock_rect);
            }
        }

        // the micro-pane dock (bottom-right of the grid, at most three)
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

        // the metric widget dock (§21.14): right edge, 20 columns, or a full-width strip when
        // the grid is narrow (<= 100 cols)
        if !self.metrics.widgets.is_empty() {
            let ascii = self.theme.ascii_glyphs;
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
                let _ = ascii;
                dock_bottom = rect.y;
            }
        }

        // overlays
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
            let lines: Vec<Line> = sheet_lines(&self.jobs)
                .into_iter()
                .map(|line| {
                    let line = if GlyphProfile::from_ascii(self.theme.ascii_glyphs)
                        == GlyphProfile::Ascii
                    {
                        fold_ascii(&line)
                    } else {
                        line
                    };
                    Line::from(Span::styled(line, style_text))
                })
                .collect();
            frame.render_widget(Paragraph::new(lines), inner);
        }
    }

    fn draw_find(
        &self,
        frame: &mut Frame,
        area: Rect,
        style_text: Style,
        style_muted: Style,
        style_accent: Style,
        style_border: Style,
    ) {
        let width = (area.width * 4 / 5).max(40).min(area.width);
        let height = (area.height * 4 / 5).max(10).min(area.height);
        let rect = centered(area, width, height);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_set(BorderToken::Modal.set(GlyphProfile::from_ascii(self.theme.ascii_glyphs)))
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
        for (index, section) in sections.iter().enumerate() {
            let x = inner.x + col_width * index as u16;
            let rect = Rect::new(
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
                    .take(usize::from(rect.height).saturating_sub(1))
                    .enumerate()
                {
                    let marker = if *section == self.find.active && row_index == self.find.cursor {
                        GlyphProfile::from_ascii(self.theme.ascii_glyphs).select()
                    } else {
                        " "
                    };
                    let row_text = if GlyphProfile::from_ascii(self.theme.ascii_glyphs)
                        == GlyphProfile::Ascii
                    {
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
                }
            }
            frame.render_widget(Paragraph::new(lines), rect);
        }
        // the query line, the dot prefix and the footer
        let query_line = format!("> {}   {}", self.find.query, self.find.prefix());
        frame.render_widget(
            Paragraph::new(query_line).style(style_text),
            Rect::new(inner.x, inner.y, inner.width, 1),
        );
        let footer = self.find.footer();
        let footer = if GlyphProfile::from_ascii(self.theme.ascii_glyphs) == GlyphProfile::Ascii {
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
