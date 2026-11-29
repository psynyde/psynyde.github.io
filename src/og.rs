//! Open Graph image generation from the bundled `og.typ` template.
//!
//! `typst-as-lib` provides the world, input injection, and file resolution;
//! the template, favicon, and fonts are embedded in the binary.

use std::io;
use std::sync::LazyLock;

use typst::foundations::{Dict, IntoValue, Str};
use typst_as_lib::{TypstEngine, TypstTemplateMainFile};
use typst_layout::PagedDocument;
use typst_render::{RenderOptions, render};

/// Values passed to `sys.inputs` in `og.typ`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub title: String,
    pub meta: String,
    pub site: String,
    pub seed: i64,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            title: "I probably forgot to put a title".to_owned(),
            meta: "2025-06-13".to_owned(),
            site: "psyny.de".to_owned(),
            seed: 0,
        }
    }
}

static ENGINE: LazyLock<TypstEngine<TypstTemplateMainFile>> = LazyLock::new(|| {
    TypstEngine::builder()
        .main_file(include_str!("../assets/og.typ"))
        .fonts([
            include_bytes!("../assets/fonts/Inter.ttf").as_slice(),
            include_bytes!("../assets/fonts/JetBrainsMonoNF-Regular.ttf").as_slice(),
        ])
        .with_static_file_resolver([(
            "favicon.svg",
            include_bytes!("../static/icons/favicon.svg").as_slice(),
        )])
        .build()
});

/// Render the template into a PNG.
///
/// The page is 1200×630pt and is rasterized at 2px/pt, yielding a
/// 2400×1260 image.
pub fn render_png(input: &Input) -> io::Result<Vec<u8>> {
    let inputs = Dict::from_iter([
        (
            Str::from("title"),
            Str::from(input.title.as_str()).into_value(),
        ),
        (
            Str::from("meta"),
            Str::from(input.meta.as_str()).into_value(),
        ),
        (
            Str::from("site"),
            Str::from(input.site.as_str()).into_value(),
        ),
        (Str::from("seed"), input.seed.into_value()),
    ]);
    let result = ENGINE.compile_with_input::<_, PagedDocument>(inputs);
    let document = result
        .output
        .map_err(|error| invalid_data(format!("og.typ compilation failed: {error}")))?;
    let page = document
        .pages()
        .first()
        .ok_or_else(|| invalid_data("og.typ produced no pages"))?;
    let pixmap = render(page, &RenderOptions::default());
    pixmap
        .encode_png()
        .map_err(|error| invalid_data(format!("failed to encode OG image: {error}")))
}

/// A stable seed for the template's decorative rings.
///
/// The template cycles through 280 horizontal and 200 vertical offsets, so a
/// post keeps the same rings on every build without colliding too quickly.
pub fn stable_seed(key: &str) -> i64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in key.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    (hash % 56_000) as i64
}

fn invalid_data(message: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}

#[cfg(test)]
mod tests {
    use super::{Input, render_png};

    #[test]
    fn renders_a_2400_by_1260_png() {
        let png = render_png(&Input::default()).expect("og.typ should compile");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");

        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
        assert_eq!((width, height), (2400, 1260));
    }
}
