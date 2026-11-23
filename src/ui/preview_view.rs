//! Preview pane renderer: renders parsed markdown in the diff area.
//!
//! Mermaid diagrams rendered as inline images by writing terminal-specific
//! escape sequences (iTerm2 OSC 1337, Kitty graphics protocol) directly
//! to stdout after ratatui's buffer flush. This bypasses ratatui's buffer
//! system which cannot represent image protocol data.

use crate::app::App;
use crate::preview::markdown::PreviewBlock;
use crate::preview::mermaid::{ImageProtocol, ImageSupport, MermaidRenderState};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;
use std::io::Write;

/// Info about where an image should be rendered (collected during layout,
/// written to stdout after ratatui flushes).
#[derive(Debug, PartialEq, Eq)]
pub struct PendingImage {
    pub path: std::path::PathBuf,
    pub x: u16,
    pub y: u16,
    pub width: u16,
    /// Visible rows, after clipping to the viewport.
    pub height: u16,
    /// Full display height, independent of the current scroll position.
    pub full_height: u16,
    /// Rows clipped off the top of the full image.
    pub clip_top: u16,
}

/// Render markdown preview. Returns pending images that need to be written
/// to stdout AFTER terminal.draw() completes.
pub fn render_preview(app: &App, frame: &mut Frame, area: Rect) -> Vec<PendingImage> {
    let pending_images = Vec::new();

    let path = get_current_md_path(app);
    let blocks = match path.as_ref().and_then(|path| {
        app.preview_cache
            .borrow_mut()
            .blocks(std::path::Path::new(path), area.width, &app.theme)
    }) {
        Some(blocks) => blocks,
        None => {
            let msg = Paragraph::new(Line::from(Span::styled(
                " Preview only available for .md files",
                Style::default().fg(Color::DarkGray),
            )));
            frame.render_widget(msg, area);
            return pending_images;
        }
    };

    let can_render_images = matches!(app.image_support, ImageSupport::Supported(_));

    // Build segments
    let mut segments: Vec<Segment> = Vec::new();

    // Title bar
    if let Some(path) = path {
        segments.push(Segment::Text(vec![
            Line::from(vec![
                Span::styled(
                    " Preview: ",
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{path} "),
                    Style::default()
                        .fg(Color::White)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::raw(""),
        ]));
    }

    for block in blocks.iter() {
        match block {
            PreviewBlock::Text(lines) => {
                segments.push(Segment::Text(lines.clone()));
            }
            PreviewBlock::Mermaid(mermaid_block) => {
                if can_render_images {
                    build_mermaid_segment(app, mermaid_block, &mut segments);
                } else {
                    let mut lines = Vec::new();
                    render_mermaid_source(mermaid_block, &mut lines);
                    lines.push(Line::raw(""));
                    segments.push(Segment::Text(lines));
                }
            }
        }
    }

    let scroll = app.ui_state.preview_scroll as u16;
    render_segments(scroll, frame, area, &segments)
}

pub(super) fn render_segments(
    scroll: u16,
    frame: &mut Frame,
    area: Rect,
    segments: &[Segment],
) -> Vec<PendingImage> {
    let mut pending_images = Vec::new();
    let mut y_content: u16 = 0;
    let mut y_screen: u16 = 0;

    for segment in segments {
        let seg_h = segment.height(area.width);
        let seg_end = y_content + seg_h;

        if seg_end <= scroll {
            y_content = seg_end;
            continue;
        }
        if y_screen >= area.height {
            break;
        }

        let clip_top = scroll.saturating_sub(y_content);
        let visible_h = seg_h.saturating_sub(clip_top).min(area.height - y_screen);
        if visible_h == 0 {
            y_content = seg_end;
            continue;
        }

        let seg_area = Rect::new(area.x, area.y + y_screen, area.width, visible_h);

        match segment {
            Segment::Text(lines) => {
                let para = Paragraph::new(lines.clone())
                    .wrap(Wrap { trim: false })
                    .scroll((clip_top, 0));
                frame.render_widget(para, seg_area);
            }
            Segment::Image { ref path } => {
                // Reserve blank space in ratatui's buffer
                let blank_lines: Vec<Line> = (0..visible_h).map(|_| Line::raw("")).collect();
                frame.render_widget(Paragraph::new(blank_lines), seg_area);

                // Preserve the full image's scale; only its visible slice is
                // sent to the terminal, including when the top is offscreen.
                let (img_cols, _) = estimate_image_size(path, seg_area.width);
                pending_images.push(PendingImage {
                    path: path.clone(),
                    x: seg_area.x,
                    y: seg_area.y,
                    width: img_cols,
                    height: seg_area.height,
                    full_height: seg_h,
                    clip_top,
                });
            }
        }

        y_screen += visible_h;
        y_content = seg_end;
    }

    pending_images
}

/// Write pending images to stdout using the appropriate terminal protocol.
/// Call this AFTER terminal.draw() so ratatui's buffer has already been flushed.
pub fn flush_images(images: &[PendingImage], protocol: ImageProtocol) {
    if images.is_empty() {
        return;
    }

    let mut stdout = std::io::stdout();
    // Image placement moves the cursor outside ratatui's knowledge. Restore it
    // afterward so its next incremental text update starts at the expected cell.
    let _ = write!(stdout, "\x1b7");
    for img in images {
        let png_data = match visible_image_png(img) {
            Ok(data) => data,
            Err(_) => continue,
        };

        match protocol {
            ImageProtocol::Iterm2 => {
                write_iterm2_image(&mut stdout, &png_data, img);
            }
            ImageProtocol::Kitty => {
                write_kitty_image(&mut stdout, &png_data, img);
            }
        }
    }
    let _ = write!(stdout, "\x1b8");
    let _ = stdout.flush();
}

/// Crop pixels in proportion to the visible terminal rows, rather than scaling
/// the entire diagram into a smaller rectangle as it enters/leaves the pane.
fn visible_image_png(img: &PendingImage) -> anyhow::Result<Vec<u8>> {
    let png = std::fs::read(&img.path)?;
    if img.clip_top == 0 && img.height == img.full_height {
        return Ok(png);
    }

    let source = image::load_from_memory(&png)?;
    let source_height = u64::from(source.height());
    let full_height = u64::from(img.full_height.max(1));
    let top = (source_height * u64::from(img.clip_top) / full_height)
        .min(source_height.saturating_sub(1));
    let bottom = (source_height * (u64::from(img.clip_top) + u64::from(img.height)))
        .div_ceil(full_height)
        .clamp(top + 1, source_height);
    let cropped = source.crop_imm(0, top as u32, source.width(), (bottom - top) as u32);
    let mut output = std::io::Cursor::new(Vec::new());
    cropped.write_to(&mut output, image::ImageFormat::Png)?;
    Ok(output.into_inner())
}

/// Delete Kitty graphics without touching text. For iTerm2, clear the screen
/// and reset ratatui's buffer; callers must then redraw the text.
pub fn clear_stale_images(
    protocol: ImageProtocol,
    terminal: &mut ratatui::Terminal<ratatui::backend::CrosstermBackend<std::io::Stdout>>,
) {
    let mut stdout = std::io::stdout();

    // For Kitty: explicitly delete all image placements
    if protocol == ImageProtocol::Kitty {
        let _ = write!(stdout, "\x1b_Ga=d,d=A,q=2;\x1b\\");
        let _ = stdout.flush();
        return;
    }

    // iTerm2 images bypass ratatui's buffer. Overwrite their cells before
    // resetting the buffer so the next draw repaints the text as well.
    if let Ok(size) = terminal.size() {
        let blank_line = " ".repeat(size.width as usize);
        for row in 0..size.height {
            let _ = write!(stdout, "\x1b[{};1H{blank_line}", row + 1);
        }
    }
    let _ = stdout.flush();

    // Reset ratatui's buffer state so the next draw rewrites all content.
    let _ = terminal.clear();
}

/// Write an image using iTerm2's inline image protocol (OSC 1337).
/// Uses cell-based dimensions so the image scales to fit the diff pane width.
fn write_iterm2_image(stdout: &mut impl Write, png_data: &[u8], img: &PendingImage) {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(png_data);

    // Move cursor to image position
    let _ = write!(stdout, "\x1b[{};{}H", img.y + 1, img.x + 1);
    // width/height in cell units — iTerm2 auto-scales the image to fit
    let _ = write!(
        stdout,
        "\x1b]1337;File=inline=1;width={w};height={h};preserveAspectRatio=1:{b64}\x07",
        w = img.width,
        h = img.height,
    );
}

/// Write an image using Kitty's graphics protocol.
/// c= columns, r= rows for cell-based sizing.
fn write_kitty_image(stdout: &mut impl Write, png_data: &[u8], img: &PendingImage) {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(png_data);

    // Move cursor to image position
    let _ = write!(stdout, "\x1b[{};{}H", img.y + 1, img.x + 1);

    // Kitty: send PNG data in chunks (max 4096 per chunk)
    let chunks: Vec<&str> = b64
        .as_bytes()
        .chunks(4096)
        .map(|c| std::str::from_utf8(c).unwrap_or(""))
        .collect();
    for (i, chunk) in chunks.iter().enumerate() {
        let more = if i < chunks.len() - 1 { 1 } else { 0 };
        if i == 0 {
            let _ = write!(
                stdout,
                "\x1b_Ga=T,f=100,t=d,C=1,q=2,c={},r={},m={more};{chunk}\x1b\\",
                img.width, img.height
            );
        } else {
            let _ = write!(stdout, "\x1b_Gm={more};{chunk}\x1b\\");
        }
    }
}

pub enum Segment {
    Text(Vec<Line<'static>>),
    Image { path: std::path::PathBuf },
}

impl Segment {
    fn height(&self, pane_width: u16) -> u16 {
        match self {
            Segment::Text(lines) => {
                if pane_width == 0 {
                    return lines.len() as u16;
                }
                let w = pane_width as usize;
                lines
                    .iter()
                    .map(|line| {
                        let char_width: usize =
                            line.spans.iter().map(|s| s.content.chars().count()).sum();
                        if char_width == 0 {
                            1
                        } else {
                            char_width.div_ceil(w)
                        }
                    })
                    .sum::<usize>() as u16
            }
            Segment::Image { ref path } => estimate_image_height(path, pane_width),
        }
    }
}

pub(super) fn build_mermaid_segment(
    app: &App,
    block: &crate::preview::mermaid::MermaidBlock,
    segments: &mut Vec<Segment>,
) {
    let state = app
        .mermaid_cache
        .as_ref()
        .map(|c| c.get_state_blocking(&block.hash))
        .unwrap_or(MermaidRenderState::Pending);

    match state {
        MermaidRenderState::Ready(path) => {
            segments.push(Segment::Image { path });
            segments.push(Segment::Text(vec![Line::raw("")]));
        }
        MermaidRenderState::Rendering => {
            segments.push(Segment::Text(vec![
                Line::from(Span::styled(
                    "  [Rendering diagram...]",
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::raw(""),
            ]));
        }
        MermaidRenderState::Pending => {
            if let Some(ref cache) = app.mermaid_cache {
                if let Some(ref tx) = app.event_tx {
                    cache.render_async(block.clone(), tx.clone());
                }
            }
            segments.push(Segment::Text(vec![
                Line::from(Span::styled(
                    "  [Rendering diagram...]",
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::raw(""),
            ]));
        }
        MermaidRenderState::Failed(err) => {
            let mut lines = vec![
                Line::from(Span::styled(
                    format!("  [Diagram error: {err}]"),
                    Style::default().fg(Color::Red).add_modifier(Modifier::DIM),
                )),
                Line::raw(""),
            ];
            render_mermaid_source(block, &mut lines);
            lines.push(Line::raw(""));
            segments.push(Segment::Text(lines));
        }
    }
}

/// Estimate the display size (columns, rows) for a mermaid image.
/// Caps the width based on the image's native pixel width so small diagrams
/// don't stretch to fill the entire pane. Preserves aspect ratio.
/// Assumes ~8 pixels per terminal column and ~16 pixels per terminal row
/// (standard monospace font at common sizes).
fn estimate_image_size(path: &std::path::Path, pane_width: u16) -> (u16, u16) {
    if let Ok(img) = image::open(path) {
        let (img_w, img_h) = (img.width() as f64, img.height() as f64);
        if img_w > 0.0 {
            // Estimate how many columns the image "naturally" needs.
            // ~8px per column is typical for monospace fonts.
            let natural_cols = (img_w / 8.0).ceil() as u16;
            // Don't exceed pane width, but also don't stretch small images
            let display_cols = natural_cols.min(pane_width);
            // Compute height preserving aspect ratio.
            // Terminal chars are ~2x taller than wide, so divide by 2.
            let aspect = img_h / img_w;
            let rows = (display_cols as f64 * aspect / 2.0).ceil() as u16;
            (display_cols.max(10).min(pane_width), rows.clamp(3, 50))
        } else {
            (pane_width.min(60), 10)
        }
    } else {
        (pane_width.min(60), 10)
    }
}

/// Estimate terminal rows needed for the image (used for layout sizing).
fn estimate_image_height(path: &std::path::Path, pane_width: u16) -> u16 {
    estimate_image_size(path, pane_width).1
}

fn render_mermaid_source(
    block: &crate::preview::mermaid::MermaidBlock,
    lines: &mut Vec<Line<'static>>,
) {
    lines.push(Line::from(Span::styled(
        "  ```mermaid".to_string(),
        Style::default().fg(Color::DarkGray),
    )));
    for src_line in block.source.lines() {
        lines.push(Line::from(Span::styled(
            format!("  {src_line}"),
            Style::default().fg(Color::Cyan),
        )));
    }
    lines.push(Line::from(Span::styled(
        "  ```".to_string(),
        Style::default().fg(Color::DarkGray),
    )));
}

fn get_current_md_path(app: &App) -> Option<String> {
    let items = app.visible_items();
    let selected = items.get(app.ui_state.selected_index)?;
    let file_idx = match selected {
        crate::app::VisibleItem::FileHeader { file_idx } => *file_idx,
        crate::app::VisibleItem::HunkHeader { file_idx, .. } => *file_idx,
        crate::app::VisibleItem::DiffLine { file_idx, .. } => *file_idx,
    };
    let file = app.displayed_diff().files.get(file_idx)?;
    let path = file.target_file.trim_start_matches("b/");
    if path.ends_with(".md") || path.ends_with(".markdown") || path.ends_with(".mdown") {
        Some(path.to_string())
    } else {
        None
    }
}

pub fn is_current_file_markdown(app: &App) -> bool {
    get_current_md_path(app).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{backend::TestBackend, Terminal};

    #[test]
    fn scrolling_crops_diagram_without_changing_its_scale() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("diagram.png");
        // Each source row has a distinct color so we can verify which part of
        // the image survives clipping, not just the output dimensions.
        image::RgbImage::from_fn(80, 160, |_, y| image::Rgb([y as u8, 0, 0]))
            .save(&path)
            .unwrap();
        let segments = vec![
            Segment::Text(vec![Line::raw("before"); 4]),
            Segment::Image { path: path.clone() },
            Segment::Text(vec![Line::raw("after")]),
        ];
        let mut terminal = Terminal::new(TestBackend::new(40, 6)).unwrap();
        // (scroll, screen y, visible rows, clipped rows, first pixel row)
        for (scroll, y, height, clip_top, first_pixel) in
            [(0, 4, 2, 0, 0), (4, 0, 6, 0, 0), (9, 0, 5, 5, 80)]
        {
            let mut images = Vec::new();
            terminal
                .draw(|f| images = render_segments(scroll, f, f.area(), &segments))
                .unwrap();
            assert_eq!(images.len(), 1);
            let img = &images[0];
            assert_eq!((img.y, img.width, img.height), (y, 10, height));
            assert_eq!((img.full_height, img.clip_top), (10, clip_top));

            let cropped = image::load_from_memory(&visible_image_png(img).unwrap())
                .unwrap()
                .to_rgb8();
            // Always 16 source pixels per display row, even at either edge.
            assert_eq!(cropped.dimensions(), (80, u32::from(height) * 16));
            assert_eq!(cropped.get_pixel(0, 0).0[0], first_pixel);
            if scroll == 9 {
                assert_eq!(terminal.backend().buffer()[(0, 5)].symbol(), "a");
            }
        }
        terminal
            .draw(|f| assert!(render_segments(14, f, f.area(), &segments).is_empty()))
            .unwrap();
        assert_eq!(terminal.backend().buffer()[(0, 0)].symbol(), "a");
        assert!(estimate_image_size(&path, 5).0 <= 5);
    }

    #[test]
    fn kitty_transfer_is_quiet_and_does_not_move_cursor() {
        let img = PendingImage {
            path: "unused.png".into(),
            x: 3,
            y: 4,
            width: 10,
            height: 5,
            full_height: 5,
            clip_top: 0,
        };
        let mut output = Vec::new();
        // Exercise multiple chunks: terminal replies must remain suppressed
        // throughout the transfer, and the payload must survive chunking.
        let data = vec![42; 6000];
        write_kitty_image(&mut output, &data, &img);
        let output = String::from_utf8(output).unwrap();
        assert!(output.starts_with("\x1b[5;4H\x1b_Ga=T,f=100,t=d,C=1,q=2,c=10,r=5,m=1;"));
        assert!(output.contains("\x1b_Gm=0;"));
        let payload: String = output
            .split("\x1b_G")
            .skip(1)
            .map(|chunk| chunk.split_once(';').unwrap().1.trim_end_matches("\x1b\\"))
            .collect();
        use base64::Engine;
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(payload)
                .unwrap(),
            data
        );
    }
}
