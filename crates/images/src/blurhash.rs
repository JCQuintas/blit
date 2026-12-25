//! Decoding of blur hashes: a few dozen characters that stand for a blur of a picture, which a
//! server sends along with an item so that something can be shown before the picture loads.
//!
//! Written from the description of the algorithm at <https://github.com/woltapp/blurhash>.

use std::f32::consts::PI;

const ALPHABET: &[u8; 83] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz#$%*+,-.:;=?@[]^_{|}~";

/// A number written in base 83, most significant digit first.
fn number(digits: &[u8]) -> Option<u32> {
    digits.iter().try_fold(0u32, |value, digit| {
        let digit = ALPHABET.iter().position(|known| known == digit)?;
        Some(value * 83 + digit as u32)
    })
}

/// One colour channel, from 0 to 255 as stored to 0 to 1 in linear light.
fn linear(stored: u32) -> f32 {
    let value = (stored & 255) as f32 / 255.;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn stored(linear: f32) -> u8 {
    let value = linear.clamp(0., 1.);
    let value = if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1. / 2.4) - 0.055
    };
    (value * 255. + 0.5) as u8
}

/// The colour the whole picture comes to: red, green, blue. A blur hash begins with it.
/// `None` when `hash` is too short to be one.
pub fn average(hash: &str) -> Option<[u8; 3]> {
    let colour = number(hash.as_bytes().get(2..6)?)?;
    Some([(colour >> 16) as u8, (colour >> 8) as u8, colour as u8])
}

/// The blur as `width` by `height` pixels, four bytes each (red, green, blue, opaque alpha),
/// row by row from the top. `None` when `hash` is not a blur hash or a size is zero.
///
/// The work grows with the number of pixels; a blur needs few. Twenty to forty a side, scaled
/// up when drawn, is plenty.
pub fn decode(hash: &str, width: usize, height: usize) -> Option<Vec<u8>> {
    let hash = hash.as_bytes();
    if hash.len() < 6 || width == 0 || height == 0 {
        return None;
    }
    // The first character says how many components there are each way, one to nine.
    let counts = number(&hash[..1])?;
    let (across, down) = ((counts % 9 + 1) as usize, (counts / 9 + 1) as usize);
    if down > 9 || hash.len() != 4 + 2 * across * down {
        return None;
    }
    // The second scales every component but the first, which is the average colour itself.
    let scale = (number(&hash[1..2])? + 1) as f32 / 166.;
    let average = number(&hash[2..6])?;
    let mut components = Vec::with_capacity(across * down);
    components.push([linear(average >> 16), linear(average >> 8), linear(average)]);
    for digits in hash[6..].chunks(2) {
        let packed = number(digits)?;
        // Each channel is one of 19 steps from -1 to 1, squared with its sign kept.
        let channel = |step: u32| {
            let value = (step as f32 - 9.) / 9.;
            value * value.abs() * scale
        };
        components.push([
            channel(packed / (19 * 19)),
            channel(packed / 19 % 19),
            channel(packed % 19),
        ]);
    }

    let mut pixels = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let mut colour = [0f32; 3];
            for (index, component) in components.iter().enumerate() {
                let (i, j) = (index % across, index / across);
                let wave = (PI * x as f32 * i as f32 / width as f32).cos()
                    * (PI * y as f32 * j as f32 / height as f32).cos();
                for (sum, part) in colour.iter_mut().zip(component) {
                    *sum += part * wave;
                }
            }
            pixels.extend([stored(colour[0]), stored(colour[1]), stored(colour[2]), 255]);
        }
    }
    Some(pixels)
}

/// The blur as a small picture file: an uncompressed BMP, which everything that shows pictures
/// can show, and which needs no encoder here. `None` under the same conditions as [`decode`].
pub fn bmp(hash: &str, width: usize, height: usize) -> Option<Vec<u8>> {
    let pixels = decode(hash, width, height)?;
    // Three bytes a pixel, each row padded to a multiple of four, after 54 bytes of headers.
    let row = (width * 3).div_ceil(4) * 4;
    let length = u32::try_from(54 + row * height).ok()?;
    let mut file = Vec::with_capacity(length as usize);
    file.extend(b"BM");
    file.extend(length.to_le_bytes());
    file.extend([0; 4]);
    file.extend(54u32.to_le_bytes());
    file.extend(40u32.to_le_bytes());
    file.extend(i32::try_from(width).ok()?.to_le_bytes());
    file.extend(i32::try_from(height).ok()?.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(24u16.to_le_bytes());
    // No compression, and nothing said about size, resolution or palette.
    file.extend([0; 24]);
    // Rows from the bottom up, each pixel as blue, green, red.
    for line in pixels.chunks(width * 4).rev() {
        for pixel in line.chunks(4) {
            file.extend([pixel[2], pixel[1], pixel[0]]);
        }
        file.resize(file.len() + row - width * 3, 0);
    }
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(mut value: u32, digits: usize) -> String {
        let mut text = vec![b'0'; digits];
        for digit in text.iter_mut().rev() {
            *digit = ALPHABET[(value % 83) as usize];
            value /= 83;
        }
        String::from_utf8(text).unwrap()
    }

    #[test]
    fn a_hash_of_one_component_is_one_colour() {
        // One by one components, any scale, and the average colour (255, 128, 0).
        let hash = format!("0{}{}", written(0, 1), written(0xff_80_00, 4));
        let pixels = decode(&hash, 3, 2).unwrap();
        assert_eq!(pixels.len(), 3 * 2 * 4);
        assert!(
            pixels.chunks(4).all(|pixel| pixel == [255, 128, 0, 255]),
            "{pixels:?}"
        );
        assert_eq!(average(&hash), Some([255, 128, 0]));
        assert_eq!(average("0"), None);
    }

    /// What a Jellyfin 12.4.0 server made of a real picture: the poster of the 4K clip in
    /// `spikes/fixtures`, pink at the top and bottom and green in the middle. Four by five
    /// components.
    #[test]
    fn a_hash_from_a_server_decodes_to_a_blur_of_its_picture() {
        let pixels = decode("d,LMDI;q$9t7#@k9ayf8[iobSJsl%LV]X4kBwJOQS0Ne", 8, 12).unwrap();
        let at = |x: usize, y: usize| {
            let pixel = &pixels[(y * 8 + x) * 4..];
            (
                i32::from(pixel[0]),
                i32::from(pixel[1]),
                i32::from(pixel[2]),
            )
        };
        let pink = |(red, green, blue)| red > green + 60 && blue > green + 60;
        let green = |(red, green, blue)| green > red + 30 && green > blue + 60;
        assert!(pink(at(4, 1)), "{:?}", at(4, 1));
        assert!(green(at(4, 6)), "{:?}", at(4, 6));
        assert!(pink(at(1, 10)), "{:?}", at(1, 10));

        // The exact values, which were compared with the poster itself scaled down to this
        // size: (243, 129, 229), (1, 129, 0) and (121, 141, 102) there.
        let near = |(red, green, blue): (i32, i32, i32), wanted: (i32, i32, i32)| {
            (red - wanted.0).abs() <= 2
                && (green - wanted.1).abs() <= 2
                && (blue - wanted.2).abs() <= 2
        };
        assert!(near(at(1, 1), (255, 156, 255)), "{:?}", at(1, 1));
        assert!(near(at(4, 6), (96, 147, 0)), "{:?}", at(4, 6));
        assert!(near(at(6, 10), (163, 152, 153)), "{:?}", at(6, 10));
    }

    #[test]
    fn the_blur_as_a_file_is_a_bitmap_with_its_rows_upside_down() {
        let hash = "d,LMDI;q$9t7#@k9ayf8[iobSJsl%LV]X4kBwJOQS0Ne";
        let (width, height) = (5, 3);
        let pixels = decode(hash, width, height).unwrap();
        let file = bmp(hash, width, height).unwrap();

        // Five pixels are fifteen bytes, padded to sixteen a row.
        assert_eq!(file.len(), 54 + 16 * 3);
        assert_eq!(&file[..2], b"BM");
        let number =
            |at: usize| u32::from_le_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]]);
        assert_eq!((number(2), number(10), number(14)), (54 + 48, 54, 40));
        assert_eq!((number(18), number(22)), (5, 3));
        assert_eq!((file[26], file[28], number(30)), (1, 24, 0));

        // The file's first row is the picture's last, and each pixel is blue, green, red.
        let last_row = &pixels[2 * width * 4..];
        assert_eq!(file[54..57], [last_row[2], last_row[1], last_row[0]]);
        let top_right = &pixels[(width - 1) * 4..];
        let at = 54 + 2 * 16 + (width - 1) * 3;
        assert_eq!(file[at..at + 3], [top_right[2], top_right[1], top_right[0]]);
        assert_eq!(file[at + 3], 0);

        assert_eq!(bmp("not a hash", 5, 3), None);
    }

    #[test]
    fn what_is_not_a_blur_hash_is_refused() {
        let good = "ddG9W[??MzU}titexI+*M_xHjEMy%NNGW;tjbvkBWrn,";
        assert!(decode(good, 4, 6).is_some());
        assert_eq!(decode(good, 0, 6), None);
        assert_eq!(decode(good, 4, 0), None);
        assert_eq!(decode("", 4, 6), None);
        assert_eq!(decode("dd", 4, 6), None);
        // One character short, one too many, and one that is not in the alphabet.
        assert_eq!(decode(&good[..good.len() - 1], 4, 6), None);
        assert_eq!(decode(&format!("{good}0"), 4, 6), None);
        assert_eq!(decode(&good.replace('W', "!"), 4, 6), None);
        assert_eq!(decode(&good.replace('W', "é"), 4, 6), None);
        // A count of components beyond nine by nine.
        assert_eq!(decode(&format!("~{}", "0".repeat(200)), 4, 6), None);
    }
}
