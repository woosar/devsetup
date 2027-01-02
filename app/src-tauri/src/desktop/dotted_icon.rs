use tauri::image::Image;

/// The amber that stands for an update in the window.
const DOT: [u8; 4] = [0xe3, 0xa0, 0x08, 0xff];
/// The dot's radius and the clear ring around it, as parts of the icon's width.
const RADIUS: f64 = 0.2;
const RING: f64 = 0.07;

/// `icon` with a dot in its lower right corner. The ring keeps the dot apart from the icon on
/// every background.
#[must_use]
pub fn dotted(icon: &Image<'_>) -> Image<'static> {
    let (width, height) = (icon.width(), icon.height());
    let size = f64::from(width);
    let radius = size * RADIUS;
    let (center_x, center_y) = (size - radius, f64::from(height) - radius);
    let rgba = icon
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(0_u32..)
        .flat_map(|(pixel, index)| {
            let x = f64::from(index % width) + 0.5;
            let y = f64::from(index / width) + 0.5;
            let distance = (x - center_x).hypot(y - center_y);
            if distance <= radius {
                DOT
            } else if distance <= radius + size * RING {
                [0; 4]
            } else {
                *pixel
            }
        })
        .collect();
    Image::new_owned(rgba, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dot_is_in_the_lower_right_corner() {
        let icon = Image::new_owned(vec![1; 32 * 32 * 4], 32, 32);
        let dotted = dotted(&icon);
        let pixel = |x: usize, y: usize| &dotted.rgba()[(y * 32 + x) * 4..][..4];
        assert_eq!(pixel(25, 25), DOT);
        assert_eq!(pixel(0, 0), [1; 4]);
        assert_eq!(pixel(17, 25), [0; 4]);
        assert_eq!(dotted.rgba().len(), icon.rgba().len());
    }
}
