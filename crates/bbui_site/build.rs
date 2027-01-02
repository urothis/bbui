//! Bake the Primer Octicon into a tintable mask without shipping an SVG decoder.
//! https://github.com/primer/octicons/blob/main/icons/mark-github-24.svg
fn main() -> Result<(), Box<dyn std::error::Error>> {
    const SVG: &str = "src/mark-github-24.svg";
    println!("cargo:rerun-if-changed={SVG}");
    let tree = resvg::usvg::Tree::from_data(&std::fs::read(SVG)?, &Default::default())?;
    // Keep the full viewBox. BBUI provides the padding around the mark.
    let mut mask = resvg::tiny_skia::Pixmap::new(120, 120).ok_or("invalid icon size")?;
    let transform = resvg::tiny_skia::Transform::from_scale(5., 5.);
    resvg::render(&tree, transform, &mut mask.as_mut());
    let alpha: Vec<_> = mask.pixels().iter().map(|p| p.alpha()).collect();
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR")?);
    std::fs::write(out.join("github.alpha"), alpha)?;
    Ok(())
}
