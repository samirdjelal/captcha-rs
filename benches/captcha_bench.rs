use captcha_rs::prelude::*;
use criterion::{Criterion, criterion_group, criterion_main};

fn bench_captcha(c: &mut Criterion) {
    let minimal = TextEngine::minimal();
    let medium = TextEngine::medium();
    let hard = TextEngine::hard();
    let service = CaptchaService::new(medium.clone(), SecretKey::new("bench-secret"));

    let mut render = c.benchmark_group("Render Only");
    render.bench_function("minimal_raster", |b| {
        b.iter(|| minimal.generate().into_image());
    });
    render.bench_function("medium_raster", |b| {
        b.iter(|| medium.generate().into_image());
    });
    render.bench_function("hard_raster", |b| {
        b.iter(|| hard.generate().into_image());
    });
    #[cfg(feature = "svg")]
    render.bench_function("medium_svg_zero_raster", |b| {
        b.iter(|| medium.generate().to_svg());
    });
    render.finish();

    let mut e2e = c.benchmark_group("End-to-End (Issue + Encode)");
    e2e.bench_function("minimal_jpeg_data_uri", |b| {
        b.iter(|| minimal.generate().to_jpeg_data_uri(80).unwrap());
    });
    e2e.bench_function("medium_issue_and_jpeg_uri", |b| {
        b.iter(|| {
            let issued = service.issue().unwrap();
            let uri = issued.challenge.to_jpeg_data_uri(80).unwrap();
            (uri, issued.token)
        });
    });
    #[cfg(feature = "svg")]
    e2e.bench_function("medium_issue_and_svg", |b| {
        b.iter(|| {
            let issued = service.issue().unwrap();
            let svg = issued.challenge.to_svg();
            (svg, issued.token)
        });
    });
    e2e.finish();
}

criterion_group!(benches, bench_captcha);
criterion_main!(benches);
