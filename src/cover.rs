//! Portada de lo que suena, según los controles multimedia de Windows.
//! No usa la cuenta de Spotify ni la red. La imagen se reduce en RAM y se descarta.
use crate::keys::{COLUMNS, ROWS};

/// Un color por posición del teclado, por filas.
pub type Grid = [[u8; 3]; COLUMNS * ROWS];

/// Muestras por zona y por lado al reducir la imagen.
const DETAIL: usize = 4;
const HUES: usize = 12;
const MAIN_COLORS: usize = 4;
/// Peso mínimo de un color principal frente a toda la portada.
const SHARE: f32 = 0.06;

type Rgb = [f32; 3];

fn peak(color: Rgb) -> f32 {
    color.into_iter().fold(0.0, f32::max)
}

/// Tono de 0 a 11 y peso de una muestra. El negro no pesa nada, porque un LED no puede
/// mostrarlo. El blanco usa un grupo propio y pesa menos que un color.
fn classify(color: Rgb) -> (usize, f32) {
    let [r, g, b] = color;
    let high = peak(color);
    let low = r.min(g).min(b);
    let chroma = high - low;
    if chroma < high * 0.2 || chroma <= 0.0 {
        return (HUES, low * 0.35);
    }
    let sector = if high == r {
        (g - b) / chroma
    } else if high == g {
        2.0 + (b - r) / chroma
    } else {
        4.0 + (r - g) / chroma
    };
    let hue = (sector * 2.0).round().rem_euclid(HUES as f32) as usize;
    (hue, chroma)
}

/// Reduce la portada a sus colores principales y da a cada zona el que tiene más cerca.
fn regions(pixels: &[u8]) -> Option<Grid> {
    let (pixels, _) = pixels.as_chunks::<4>();
    if pixels.len() != COLUMNS * ROWS * DETAIL * DETAIL {
        return None;
    }
    // Peso y suma de color por tono, y peso de cada tono en cada zona.
    let mut weight = [0.0; HUES + 1];
    let mut sum = [[0.0; 3]; HUES + 1];
    let mut place = [[0.0; HUES + 1]; COLUMNS * ROWS];
    for (i, &[r, g, b, _]) in pixels.iter().enumerate() {
        let color = [r, g, b].map(|c| (f32::from(c) / 255.0).powf(2.2));
        let (hue, amount) = classify(color);
        let (x, y) = (i % (COLUMNS * DETAIL), i / (COLUMNS * DETAIL));
        weight[hue] += amount;
        place[y / DETAIL * COLUMNS + x / DETAIL][hue] += amount;
        for c in 0..3 {
            sum[hue][c] += color[c] * amount;
        }
    }
    let total: f32 = weight.iter().sum();
    if total / (pixels.len() as f32) < 0.0005 {
        return None;
    }
    // Cada color principal reúne su tono y los dos vecinos.
    let mut main: Vec<(Vec<usize>, Rgb)> = vec![];
    while main.len() < MAIN_COLORS {
        let best = (0..=HUES)
            .max_by(|&a, &b| weight[a].total_cmp(&weight[b]))
            .unwrap_or(HUES);
        let group = if best == HUES {
            vec![HUES]
        } else {
            vec![best, (best + 1) % HUES, (best + HUES - 1) % HUES]
        };
        if group.iter().map(|&h| weight[h]).sum::<f32>() < total * SHARE {
            break;
        }
        let mut color: Rgb = std::array::from_fn(|c| group.iter().map(|&h| sum[h][c]).sum());
        if best == HUES {
            color = [1.0; 3];
        }
        for &h in &group {
            weight[h] = 0.0;
            sum[h] = [0.0; 3];
        }
        // Los LED se ven pálidos. Se quita parte del blanco y se usa todo el brillo.
        let low = color.into_iter().fold(f32::MAX, f32::min);
        if best != HUES {
            color = color.map(|c| c - low * 0.6);
        }
        let high = peak(color);
        main.push((group, color.map(|c| c / high)));
    }
    Some(std::array::from_fn(|i| {
        let mut mixed = [0.0; 3];
        for (group, color) in &main {
            let near: f32 = place
                .iter()
                .enumerate()
                .map(|(j, hues)| {
                    let dx = (i % COLUMNS).abs_diff(j % COLUMNS) as f32;
                    let dy = (i / COLUMNS).abs_diff(j / COLUMNS) as f32;
                    let amount: f32 = group.iter().map(|&h| hues[h]).sum();
                    amount / (1.0 + dx * dx + dy * dy).powi(2)
                })
                .sum();
            // Al elevarlo domina el más cercano y solo se mezclan los bordes.
            for c in 0..3 {
                mixed[c] += color[c] * near.powi(3);
            }
        }
        let high = peak(mixed).max(f32::MIN_POSITIVE);
        mixed.map(|c| (c / high * 255.0).round() as u8)
    }))
}

#[cfg(windows)]
pub use media::watch;

#[cfg(windows)]
mod media {
    use super::{DETAIL, Grid, regions};
    use crate::audio::Com;
    use crate::keys::{COLUMNS, ROWS};
    use std::sync::{Mutex, Weak};
    use std::thread;
    use std::time::Duration;
    use windows::Graphics::Imaging::{
        BitmapAlphaMode, BitmapBounds, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat,
        BitmapTransform, ColorManagementMode, ExifOrientationMode,
    };
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
    };
    use windows::core::Result;

    fn is_spotify(session: &Session) -> bool {
        session
            .SourceAppUserModelId()
            .is_ok_and(|id| id.to_string().to_lowercase().contains("spotify"))
    }

    /// Prefiere Spotify. Si no está abierto, usa lo que Windows considera actual.
    fn read(manager: &Manager) -> Result<Option<Grid>> {
        let session = match manager.GetSessions()?.into_iter().find(is_spotify) {
            Some(session) => session,
            None => manager.GetCurrentSession()?,
        };
        let stream = session
            .TryGetMediaPropertiesAsync()?
            .get()?
            .Thumbnail()?
            .OpenReadAsync()?
            .get()?;
        let decoder = BitmapDecoder::CreateAsync(&stream)?.get()?;
        let transform = BitmapTransform::new()?;
        transform.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
        let (width, height) = ((COLUMNS * DETAIL) as u32, (ROWS * DETAIL) as u32);
        transform.SetScaledWidth(width)?;
        transform.SetScaledHeight(height)?;
        transform.SetBounds(BitmapBounds {
            X: 0,
            Y: 0,
            Width: width,
            Height: height,
        })?;
        let pixels = decoder
            .GetPixelDataTransformedAsync(
                BitmapPixelFormat::Rgba8,
                BitmapAlphaMode::Ignore,
                &transform,
                ExifOrientationMode::RespectExifOrientation,
                ColorManagementMode::ColorManageToSRgb,
            )?
            .get()?
            .DetachPixelData()?;
        Ok(regions(&pixels))
    }

    /// Actualiza la portada hasta que el destino deja de existir.
    pub fn watch(cover: Weak<Mutex<Option<Grid>>>) {
        let Ok(_com) = Com::start() else { return };
        let Ok(manager) = Manager::RequestAsync().and_then(|request| request.get()) else {
            return;
        };
        while let Some(shared) = cover.upgrade() {
            // Sin portada o sin reproductor, el efecto usa sus propios colores.
            let next = read(&manager).ok().flatten();
            if let Ok(mut shared) = shared.lock() {
                *shared = next;
            }
            drop(shared);
            thread::sleep(Duration::from_secs(2));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = COLUMNS * DETAIL;
    const HEIGHT: usize = ROWS * DETAIL;

    fn image(color: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        (0..WIDTH * HEIGHT)
            .flat_map(|i| {
                let [r, g, b] = color(i % WIDTH, i / WIDTH);
                [r, g, b, 255]
            })
            .collect()
    }

    #[test]
    fn main_colors_fill_their_side_and_black_disappears() {
        // Fondo casi negro, un cuadro rosa a la izquierda y uno azul a la derecha.
        let grid = regions(&image(|x, y| match (x, y) {
            (8..16, 8..16) => [230, 30, 120],
            (48..56, 8..16) => [20, 60, 220],
            _ => [8, 6, 10],
        }))
        .unwrap();
        for color in grid {
            assert_eq!(color.into_iter().max(), Some(255));
        }
        let (left, right) = (grid[0], grid[COLUMNS - 1]);
        assert!(left[0] == 255 && left[2] < 120, "{left:?}");
        assert!(right[2] == 255 && right[0] < 40, "{right:?}");
    }

    #[test]
    fn white_covers_stay_white_and_small_details_do_not_take_over() {
        let grid = regions(&image(|x, y| {
            if x == 0 && y == 0 {
                [255, 0, 0]
            } else {
                [180, 180, 180]
            }
        }))
        .unwrap();
        assert_eq!(grid, [[255; 3]; COLUMNS * ROWS]);
    }

    #[test]
    fn red_on_both_sides_of_the_hue_circle_is_one_color() {
        assert_eq!(classify([1.0, 0.0, 0.0]).0, 0);
        assert_eq!(classify([1.0, 0.0, 0.1]).0, 0);
        assert_eq!(classify([1.0, 0.0, 0.5]).0, 11);
        assert_eq!(classify([0.0, 1.0, 0.0]).0, 4);
        assert_eq!(classify([0.0, 0.0, 1.0]).0, 8);
        assert_eq!(classify([0.0; 3]), (HUES, 0.0));
    }

    #[test]
    fn black_or_incomplete_images_are_not_a_cover() {
        assert_eq!(regions(&image(|_, _| [0; 3])), None);
        assert_eq!(regions(&[200; 40]), None);
    }
}
