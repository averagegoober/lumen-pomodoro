pub fn blurred() -> Vec<[u8; 4]> {
    // Cache three light fields in a single small RGB texture. Blur once at startup.
    let mut pixels = vec![[0u8; 4]; 80 * 112];
    for y in 0..112 {
        for x in 0..80 {
            let u = x as f32 / 80.;
            let v = y as f32 / 112.;
            let glow = |a: f32, b: f32, s: f32| {
                (255. * (-((u - a).powi(2) + (v - b).powi(2)) * s).exp()) as u8
            };
            pixels[y * 80 + x] = [
                glow(0.08, 0.12, 12.),
                glow(0.99, 0.72, 13.),
                glow(0.28, 1.05, 24.),
                255,
            ];
        }
    }
    for stride in [1, 80] {
        let src = pixels.clone();
        for y in 6..106 {
            for x in 6..74 {
                let i = y * 80 + x;
                for c in 0..3 {
                    pixels[i][c] = ((0..13)
                        .map(|k| src[i + k * stride - 6 * stride][c] as u32)
                        .sum::<u32>()
                        / 13) as u8
                }
            }
        }
    }
    pixels
}
