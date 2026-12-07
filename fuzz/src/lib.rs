use std::sync::{LazyLock, Once};

use raw_pipeline::edits::Edits;
use raw_pipeline::{CpuRenderer, OutputFormat, RawFrame, RenderOptions};
use raw_pipeline_testkit::frames::{as_raw, synthetic_frame};

const FRAME_WIDTH: usize = 24;
const FRAME_HEIGHT: usize = 16;
const OWN_SOURCES: [&str; 3] = [
    "/crates/raw-pipeline/",
    "/crates/raw-pipeline-testkit/",
    "/rustc/",
];

static RENDERER: LazyLock<CpuRenderer> = LazyLock::new(CpuRenderer::new);
static FRAME: LazyLock<RawFrame> =
    LazyLock::new(|| as_raw(synthetic_frame(FRAME_WIDTH, FRAME_HEIGHT)));
static HOOK: Once = Once::new();

fn is_own_source(file: &str) -> bool {
    !file.starts_with('/') || OWN_SOURCES.iter().any(|dir| file.contains(dir))
}

pub fn abort_on_own_panics() {
    HOOK.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            if info.location().is_none_or(|at| is_own_source(at.file())) {
                eprintln!("{info}");
                std::process::abort();
            }
        }));
    });
}

pub fn tiny_options() -> RenderOptions {
    RenderOptions {
        max_edge: FRAME_WIDTH as u32,
        output: OutputFormat::Rgb8,
        ..Default::default()
    }
}

pub fn render_tiny(edits: &Edits, options: &RenderOptions) {
    let Ok(image) = RENDERER.render(&FRAME, edits, options) else {
        return;
    };
    let expected = image.width as usize * image.height as usize * 3;
    assert_eq!(
        image.bytes.len(),
        expected,
        "rgb8 buffer must match its dimensions"
    );
}

pub fn assert_finite(values: impl IntoIterator<Item = f32>, what: &str) {
    for value in values {
        assert!(
            value.is_finite(),
            "{what} holds a non-finite value: {value}"
        );
    }
}
