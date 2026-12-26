//! Makes `assets/icon.png` and `assets/icon.ico` from `assets/icon.svg`:
//! `cargo run -p tr-print --example icon`

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let svg = std::fs::read_to_string(root.join("icon.svg"))?;
    std::fs::write(root.join("icon.png"), tr_print::png(&svg, 1.0)?)?;
    // An .ico may hold one PNG of 256 pixels.
    let small = tr_print::png(&svg, 0.25)?;
    let mut ico = vec![0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 32, 0];
    ico.extend(u32::try_from(small.len())?.to_le_bytes());
    ico.extend(22u32.to_le_bytes());
    ico.extend(small);
    std::fs::write(root.join("icon.ico"), ico)?;
    Ok(())
}
