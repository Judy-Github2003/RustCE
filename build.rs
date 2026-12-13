#[cfg(all(feature = "desktop", windows))]
fn main() {
    use std::{fs, path::PathBuf};
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    // The same geometric R as the desktop header. Render multiple DPI sizes.
    let mut ico = vec![0, 0, 1, 0, 4, 0];
    let mut frames = vec![];
    for n in [16u32, 32, 64, 128] {
        let mut data = Vec::<u8>::new();
        for word in [40, n, n * 2, 0x0020_0001, 0, n * n * 4, 0, 0, 0, 0] {
            data.extend(word.to_le_bytes());
        }
        let mut rgba = vec![];
        for y in 0..n {
            for x in 0..n {
                let mut pixel = [0u32; 4];
                for j in 0..4 {
                    for i in 0..4 {
                        let dx = (4 * x + i) as f32 + 0.5;
                        let dy = (4 * y + j) as f32 + 0.5;
                        let (u, v) = (9. * dx / n as f32, 9. * dy / n as f32);
                        let dist = |z: f32| (z - 18.).abs().max(8.) - 8.;
                        if dist(u).powi(2) + dist(v).powi(2) > 100. {
                            continue;
                        }
                        let bar = (8.0..13.0).contains(&u) && (15.0..28.0).contains(&v);
                        let bowl = (9.0..21.0).contains(&v)
                            && u >= 8.
                            && u <= 28. - (v - 15.).abs()
                            && ((v - 15.).abs() >= 2. || (u >= 22. - (v - 15.).abs()));
                        let leg = (18.0..28.0).contains(&v) && (v - 7.).max(12.) <= u && u <= v;
                        let rgb = if bar || bowl || leg {
                            [255, 255, 255]
                        } else {
                            [25, 26, 29]
                        };
                        for k in 0..3 {
                            pixel[k] += rgb[k];
                        }
                        pixel[3] += 1;
                    }
                }
                let samples = pixel[3].max(1);
                rgba.extend_from_slice(&[
                    (pixel[0] / samples) as u8,
                    (pixel[1] / samples) as u8,
                    (pixel[2] / samples) as u8,
                    (pixel[3] * 255 / 16) as u8,
                ]);
            }
        }
        if n == 64 {
            fs::write(out.join("icon.rgba"), &rgba).unwrap();
        }
        for row in rgba.chunks_exact(n as usize * 4).rev() {
            for p in row.as_chunks::<4>().0 {
                data.extend([p[2], p[1], p[0], p[3]]);
            }
        }
        data.resize(data.len() + (n * n.div_ceil(32) * 4) as usize, 0);
        ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((data.len() as u32).to_le_bytes());
        ico.extend((6 + 16 * 4 + frames.len() as u32).to_le_bytes());
        frames.extend(data);
    }
    ico.extend(frames);
    let path = out.join("rustce.ico");
    fs::write(&path, ico).unwrap();
    let rc = out.join("rustce.rc");
    fs::write(
        &rc,
        format!(
            "1 ICON \"{}\"\n",
            path.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    embed_resource::compile(rc, embed_resource::NONE)
        .manifest_required()
        .expect("compile Windows application icon");
}

#[cfg(not(all(feature = "desktop", windows)))]
fn main() {}
