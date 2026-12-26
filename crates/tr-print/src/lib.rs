//! SVG pages to PDF and PNG. Only the font shipped in `fonts/` (Inter) is
//! used, so a print looks the same on every computer.

use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref};
use resvg::{tiny_skia, usvg};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
#[error("could not make the page: {0}")]
pub struct PrintError(String);

fn err(e: impl std::fmt::Display) -> PrintError {
    PrintError(e.to_string())
}

fn tree(svg: &str) -> Result<usvg::Tree, PrintError> {
    let mut db = usvg::fontdb::Database::new();
    db.load_font_data(include_bytes!("../fonts/Inter-Regular.ttf").to_vec());
    db.load_font_data(include_bytes!("../fonts/Inter-SemiBold.ttf").to_vec());
    let opt = usvg::Options {
        font_family: "Inter".into(),
        fontdb: Arc::new(db),
        ..Default::default()
    };
    usvg::Tree::from_str(svg, &opt).map_err(err)
}

/// All pages in one file.
pub fn pdf(pages: &[String]) -> Result<Vec<u8>, PrintError> {
    let mut alloc = Ref::new(1);
    let (catalog, page_tree) = (alloc.bump(), alloc.bump());
    let mut pdf = Pdf::new();
    pdf.catalog(catalog).pages(page_tree);
    let ids: Vec<Ref> = pages.iter().map(|_| alloc.bump()).collect();
    pdf.pages(page_tree)
        .kids(ids.iter().copied())
        .count(ids.len() as i32);
    for (svg, page_id) in pages.iter().zip(&ids) {
        let tree = tree(svg)?;
        let (w, h) = (tree.size().width(), tree.size().height());
        let (chunk, drawing) =
            svg2pdf::to_chunk(&tree, svg2pdf::ConversionOptions::default()).map_err(err)?;
        // Its numbers start at 1 again: give it new ones.
        let mut map = HashMap::new();
        let chunk = chunk.renumber(|old| *map.entry(old).or_insert_with(|| alloc.bump()));
        let Some(drawing) = map.get(&drawing).copied() else {
            return Err(err("empty page"));
        };
        let content_id = alloc.bump();
        let name = Name(b"S1");
        let mut page = pdf.page(*page_id);
        page.media_box(Rect::new(0.0, 0.0, w, h));
        page.parent(page_tree);
        page.contents(content_id);
        page.resources().x_objects().pair(name, drawing);
        page.finish();
        let mut c = Content::new();
        c.save_state()
            .transform([w, 0.0, 0.0, h, 0.0, 0.0])
            .x_object(name)
            .restore_state();
        pdf.stream(content_id, &c.finish());
        pdf.extend(&chunk);
    }
    Ok(pdf.finish())
}

/// One page as a picture, `scale` pixels per point.
pub fn png(page: &str, scale: f32) -> Result<Vec<u8>, PrintError> {
    let tree = tree(page)?;
    let (w, h) = (tree.size().width() * scale, tree.size().height() * scale);
    let mut map = tiny_skia::Pixmap::new(w.round() as u32, h.round() as u32)
        .ok_or_else(|| err("empty page"))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut map.as_mut(),
    );
    map.encode_png().map_err(err)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use tr_core::{demo, svg};

    #[test]
    fn the_demos_print() {
        for (name, mut p) in [("stream", demo::stream()), ("concert", demo::concert())] {
            tr_core::list::number(&mut p);
            p.meta.venue = "A & B <\u{1}>".into();
            let ids: Vec<_> = p.sheets.iter().map(|s| s.id).collect();
            let pages = svg::pages(&p, &ids, true, true, svg::Paper::A4);
            assert!(pages.len() > ids.len());
            let doc = pdf(&pages).unwrap();
            assert!(doc.starts_with(b"%PDF"));
            // Without its "text" feature svg2pdf leaves all text out, silently.
            assert!(
                doc.windows(9).any(|w| w == b"/FontFile"),
                "the PDF has no font, so no text"
            );
            let pic = png(&pages[0], 2.0).unwrap();
            assert!(pic.len() > 10_000);
            if let Some(dir) = std::env::var_os("TRACE_SHOTS") {
                let dir = std::path::PathBuf::from(dir);
                std::fs::write(dir.join(format!("{name}.pdf")), doc).unwrap();
                for (i, page) in pages.iter().enumerate() {
                    std::fs::write(
                        dir.join(format!("print-{name}-{i}.png")),
                        png(page, 2.0).unwrap(),
                    )
                    .unwrap();
                }
            }
        }
    }
}
