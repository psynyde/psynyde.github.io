//! Build-time asset optimization.
//!
//! Sources in `static/` and `templates/` stay readable. Text assets are
//! minified in memory and written to `dist/` once: Lightning CSS for
//! stylesheets, Oxc for JavaScript, and minify-html for pages (including their
//! inline `<style>` and `<script>` blocks).

use std::fs;
use std::io;
use std::path::Path;

use lightningcss::printer::PrinterOptions;
use lightningcss::stylesheet::{MinifyOptions, ParserOptions, StyleSheet};
use minify_html::Cfg;
use minify_html::minify as minify_html_bytes;
use oxc::allocator::Allocator;
use oxc::codegen::{Codegen, CodegenOptions};
use oxc::minifier::{Minifier, MinifierOptions};
use oxc::parser::Parser;
use oxc::span::SourceType;

/// Minify a stylesheet with Lightning CSS.
pub fn css(source: &str) -> io::Result<String> {
    let mut stylesheet = StyleSheet::parse(source, ParserOptions::default())
        .map_err(|error| invalid_data(error.to_string()))?;
    stylesheet
        .minify(MinifyOptions::default())
        .map_err(|error| invalid_data(error.to_string()))?;
    let options = PrinterOptions {
        minify: true,
        ..PrinterOptions::default()
    };
    let output = stylesheet
        .to_css(options)
        .map_err(|error| invalid_data(error.to_string()))?;
    Ok(output.code)
}

/// Minify JavaScript with Oxc: constant folding, dead-code removal, mangling.
pub fn js(source: &str) -> io::Result<String> {
    let allocator = Allocator::default();
    // `app.js` is loaded as a classic script (`<script defer src=...>`), not a module.
    let parsed = Parser::new(&allocator, source, SourceType::script()).parse();
    if !parsed.diagnostics.is_empty() {
        let message = parsed
            .diagnostics
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ");
        return Err(invalid_data(message));
    }

    let mut program = parsed.program;
    let result = Minifier::new(MinifierOptions::default()).minify(&allocator, &mut program);
    let output = Codegen::new()
        .with_options(CodegenOptions::minify())
        .with_scoping(result.scoping)
        .with_private_member_mappings(result.class_private_mappings)
        .build(&program);
    Ok(output.code)
}

/// Minify an HTML document, including inline CSS and JavaScript.
pub fn html(source: &str) -> io::Result<String> {
    let mut cfg = Cfg::new();
    cfg.minify_css = true;
    cfg.minify_js = true;
    let bytes = minify_html_bytes(source.as_bytes(), &cfg);
    String::from_utf8(bytes).map_err(|error| invalid_data(error.to_string()))
}

/// Minify `source` according to `path`'s extension and write it once.
///
/// Unrecognized extensions (fonts, images, icons, the web manifest) are written
/// unchanged.
pub fn write_asset(path: &Path, source: &str) -> io::Result<()> {
    let optimized = match path.extension().and_then(|extension| extension.to_str()) {
        Some("css") => css(source)?,
        Some("js") => js(source)?,
        Some("html") => html(source)?,
        _ => source.to_owned(),
    };
    fs::write(path, optimized)
}

/// Copy `from` to `to`, minifying text assets on the way.
pub fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    if is_minifiable(from) {
        write_asset(to, &fs::read_to_string(from)?)
    } else {
        fs::copy(from, to).map(|_| ())
    }
}

fn is_minifiable(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("css" | "js" | "html")
    )
}

fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

#[cfg(test)]
mod tests {
    use super::{copy_file, css, html, js, write_asset};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("blog-minify-{label}-{nanos}"))
    }

    #[test]
    fn css_is_minified() {
        let output = css("body {\n  color: red;\n  margin: 0px;\n}\n").unwrap();
        assert_eq!(output, "body{color:red;margin:0}");
    }

    #[test]
    fn js_is_minified_and_mangled() {
        let output =
            js("function greet(name) { return 'hello ' + name; }\nconsole.log(greet('world'));\n")
                .unwrap();
        assert!(!output.contains('\n'));
        assert!(output.contains("hello "));
        assert!(output.len() < 80);
    }

    #[test]
    fn html_keeps_content_and_strips_whitespace() {
        let output = html("<!doctype html>\n<html>\n<body>\n  <p>Hello <strong>world</strong></p>\n</body>\n</html>\n").unwrap();
        assert!(output.starts_with("<!doctype html>"));
        assert!(output.contains("<strong>world</strong>"));
        assert!(!output.contains('\n'));
    }

    #[test]
    fn write_asset_minifies_by_extension() {
        let root = temp_dir("write");
        std::fs::create_dir_all(&root).unwrap();
        write_asset(&root.join("site.css"), "p {\n  color: red;\n}\n").unwrap();
        write_asset(&root.join("app.js"), "const x = 1;\n").unwrap();
        write_asset(&root.join("index.html"), "<p> hi </p>\n").unwrap();
        write_asset(&root.join("data.txt"), " unchanged \n").unwrap();

        assert_eq!(
            std::fs::read_to_string(root.join("site.css")).unwrap(),
            "p{color:red}"
        );
        assert!(
            !std::fs::read_to_string(root.join("app.js"))
                .unwrap()
                .contains('\n')
        );
        assert_eq!(
            std::fs::read_to_string(root.join("index.html")).unwrap(),
            "<p>hi"
        );
        assert_eq!(
            std::fs::read_to_string(root.join("data.txt")).unwrap(),
            " unchanged \n"
        );

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn copy_file_minifies_text_and_passes_binary_through() {
        let root = temp_dir("copy");
        let source = root.join("source");
        let target = root.join("target");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(source.join("site.css"), "p {\n  color: red;\n}\n").unwrap();
        std::fs::write(source.join("logo.png"), b"\x89PNG\r\n").unwrap();

        copy_file(&source.join("site.css"), &target.join("site.css")).unwrap();
        copy_file(&source.join("logo.png"), &target.join("logo.png")).unwrap();

        assert_eq!(
            std::fs::read_to_string(target.join("site.css")).unwrap(),
            "p{color:red}"
        );
        assert_eq!(
            std::fs::read(target.join("logo.png")).unwrap(),
            b"\x89PNG\r\n"
        );

        std::fs::remove_dir_all(root).unwrap();
    }
}
