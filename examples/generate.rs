use captcha_rs::prelude::*;
use image::GenericImageView;
use std::fs;
use std::path::Path;

const SUNSET_PALETTE: Palette = palette! {
    bg: "#1e1b4b",
    gradient: "#312e81",
    fg: ["#fbbf24", "#fb7185", "#38bdf8", "#a78bfa"],
    shadow: "#0f0d2e",
};

fn main() {
    let images_dir = Path::new("images");
    fs::create_dir_all(images_dir).expect("Failed to create images directory");

    println!("Generating preset gallery (Light & Dark)...");

    let presets = [
        ("easy", Difficulty::Easy, 11, 21),
        ("medium", Difficulty::Medium, 12, 22),
        ("hard", Difficulty::Hard, 13, 23),
        ("extreme", Difficulty::Extreme, 14, 24),
    ];

    for (name, diff, seed_light, seed_dark) in presets {
        let light = TextEngine::preset(diff).seed(seed_light).generate();
        light
            .save(images_dir.join(format!("preset-{name}-light.png")))
            .expect("save light preset");

        let dark = TextEngine::preset(diff)
            .dark_mode(true)
            .seed(seed_dark)
            .generate();
        dark.save(images_dir.join(format!("preset-{name}-dark.png")))
            .expect("save dark preset");

        println!(
            "  {name:7} | light='{}' | dark='{}'",
            light.prompt(),
            dark.prompt()
        );
    }

    println!("Generating challenge modes & custom palette previews...");

    let math = TextEngine::preset(Difficulty::Medium)
        .dark_mode(true)
        .mode(ChallengeMode::Math)
        .size(220, 70)
        .seed(6)
        .generate();
    math.save(images_dir.join("mode-math.png"))
        .expect("save math captcha");
    println!(
        "  math    | prompt='{}' (answer='{}')",
        math.prompt(),
        math.answer()
    );

    let custom = captcha! {
        preset: Hard,
        size: (220, 70),
        palette: SUNSET_PALETTE,
        seed: 42,
        filters: [Elastic::new(1.8, 0.05)],
    };
    custom
        .save(images_dir.join("mode-custom-palette.png"))
        .expect("save custom palette captcha");
    println!("  custom  | answer='{}'", custom.answer());

    println!("Generating interactive puzzle previews (Slider & Rotate)...");

    let slider = SliderEngine::builder()
        .size(260, 130)
        .piece_size(40)
        .dark_mode(true)
        .seed(10)
        .generate();
    let mut slider_preview = slider.background().to_rgba8();
    let piece = slider.piece().to_rgba8();
    let piece_x = 18u32;
    let piece_y = slider.y();
    for (px, py, pixel) in piece.enumerate_pixels() {
        let alpha = pixel.0[3] as f32 / 255.0;
        if alpha <= 0.01 {
            continue;
        }
        let tx = piece_x + px;
        let ty = piece_y + py;
        if tx < slider_preview.width() && ty < slider_preview.height() {
            let dst = slider_preview.get_pixel_mut(tx, ty);
            let inv = 1.0 - alpha;
            dst.0[0] = (dst.0[0] as f32 * inv + pixel.0[0] as f32 * alpha).round() as u8;
            dst.0[1] = (dst.0[1] as f32 * inv + pixel.0[1] as f32 * alpha).round() as u8;
            dst.0[2] = (dst.0[2] as f32 * inv + pixel.0[2] as f32 * alpha).round() as u8;
            dst.0[3] = 255;
        }
    }
    slider_preview
        .save(images_dir.join("puzzle-slider.png"))
        .expect("save slider preview");

    let rotate = RotateEngine::builder()
        .size(130)
        .dark_mode(true)
        .seed(11)
        .generate();
    let (rw, rh) = rotate.image().dimensions();
    rotate
        .image()
        .save(images_dir.join("puzzle-rotate.png"))
        .expect("save rotate preview");
    println!(
        "  puzzles | slider target_x={} | rotate {}x{} target={}deg",
        slider.expected_x(),
        rw,
        rh,
        rotate.expected_angle_deg()
    );

    println!("Done! All README gallery images regenerated in 'images/'.");
}
