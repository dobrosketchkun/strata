fn main() -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all("target/previews")?;
    let path = std::path::Path::new("target/previews/sounds.wav");
    strata::audio::preview(path)?;
    println!("Saved {}", path.display());
    Ok(())
}
