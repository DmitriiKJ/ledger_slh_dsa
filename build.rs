use image::{ImageFormat, ImageReader, Pixel};

fn main() {
    println!("cargo:rerun-if-changed=script.ld");
    println!("cargo:rerun-if-changed=icons/crab_14x14.gif");
    println!("cargo:rerun-if-changed=icons/mask_14x14.gif");
    println!("cargo:rerun-if-changed=slh_dsa/");

    // ── Glyph generation (host-side) ─────────────────────────────────────────
    let path = std::path::PathBuf::from("icons");
    let reader = ImageReader::open(path.join("crab_14x14.gif")).unwrap();
    let img = reader.decode().unwrap();
    let mut gray = img.into_luma8();

    let mask = ImageReader::open(path.join("mask_14x14.gif"))
        .unwrap()
        .decode()
        .unwrap()
        .into_luma8();

    for (x, y, mask_pixel) in mask.enumerate_pixels() {
        let mask_value = mask_pixel[0];
        let mut gray_pixel = *gray.get_pixel(x, y);
        if mask_value == 0 {
            gray_pixel = image::Luma([0]);
        } else {
            gray_pixel.invert();
        }
        gray.put_pixel(x, y, gray_pixel);
    }

    let glyph_path = std::path::PathBuf::from("glyphs");
    gray.save_with_format(glyph_path.join("home_nano_nbgl.png"), ImageFormat::Png)
        .unwrap();

    // ── SLH-DSA C library (cross-compiled for the Ledger target) ─────────────
    build_slh_dsa();
}

fn build_slh_dsa() {
    let cargo_target = std::env::var("TARGET").unwrap_or_default();

    // Map Ledger custom target names to the clang -mcpu flag.
    // Skip compilation when building for a host target (e.g., the build script
    // itself runs on the host).
    let cpu = match cargo_target.as_str() {
        "nanosplus" | "stax" | "flex" | "apex_p" => "cortex-m35p+nodsp",
        "nanox" => "cortex-m3",
        _ => return,
    };
    let device_name = cargo_target.as_str();

    cc::Build::new()
        .compiler("clang")
        .target("thumbv8m.main-none-eabi")
        .include("slh_dsa")
        // Clang target and CPU (device-specific)
        .flag("--target=arm-none-eabi")
        .flag(&format!("-mcpu={}", cpu))
        .flag("-mthumb")
        .flag("-msoft-float")
        .flag("-mlittle-endian")
        // Match the Ledger SDK build flags
        .flag("--sysroot=/usr/lib/arm-none-eabi")
        .flag("-ffunction-sections")
        .flag("-fdata-sections")
        .flag("-fshort-enums")
        .flag("-funsigned-char")
        .flag("-fropi")
        .flag("-frwpi")
        .flag("-fno-jump-tables")
        .flag("-mno-unaligned-access")
        .flag("-O3") // speed-optimize C regardless of Rust opt-level='z'
        .flag("-std=c99")
        .flag("-w") // suppress warnings from third-party C code
        .file("slh_dsa/sha2_256.c")
        .file("slh_dsa/sha2_512.c")
        .file("slh_dsa/sha3_api.c")
        .file("slh_dsa/sha3_f1600.c")
        .file("slh_dsa/slh_dsa.c")
        .file("slh_dsa/slh_prehash.c")
        .file("slh_dsa/slh_sha2.c")
        .file("slh_dsa/slh_shake.c")
        .file("slh_dsa/slh_ledger.c")
        .compile("slh_dsa");
}
