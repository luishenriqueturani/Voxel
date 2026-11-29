//! Ajusta a máscara pintada na prévia ao tamanho da imagem no disco.

use std::io::Cursor;
use std::path::Path;

use image::ImageFormat;
use image::imageops::FilterType;

use crate::ImagingError;

/// Redimensiona a máscara PNG para o tamanho da origem. A prévia da UI cabe em 2048 px.
///
/// # Errors
///
/// Falha se a máscara ou a origem não forem imagens.
pub fn fit_mask_to_source(mask_png: &[u8], source: &Path) -> Result<Vec<u8>, ImagingError> {
    let (width, height) = image::image_dimensions(source)?;
    let mask = image::load_from_memory(mask_png)?;
    if mask.width() == width && mask.height() == height {
        return Ok(mask_png.to_vec());
    }
    let scaled = mask.resize_exact(width, height, FilterType::Nearest);
    let mut bytes = Vec::new();
    scaled.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::fit_mask_to_source;
    use image::{ImageFormat, Rgba, RgbaImage};
    use std::io::Cursor;

    fn png_bytes(image: RgbaImage) -> Vec<u8> {
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .expect("png");
        bytes
    }

    #[test]
    fn mascara_do_mesmo_tamanho_fica_igual() {
        let dir = std::env::temp_dir().join(format!("voxel-mask-same-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("pasta");
        let source = dir.join("origem.png");
        RgbaImage::from_pixel(4, 2, Rgba([1, 2, 3, 255]))
            .save(&source)
            .expect("origem");
        let encoded = png_bytes(RgbaImage::from_pixel(4, 2, Rgba([255, 255, 255, 255])));
        let fitted = fit_mask_to_source(&encoded, &source).expect("máscara");
        assert_eq!(fitted, encoded);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mascara_da_previa_ganha_o_tamanho_da_origem() {
        let dir = std::env::temp_dir().join(format!("voxel-mask-fit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("pasta");
        let source = dir.join("origem.png");
        RgbaImage::from_pixel(8, 4, Rgba([1, 2, 3, 255]))
            .save(&source)
            .expect("origem");
        let mut mask = RgbaImage::new(2, 1);
        mask.put_pixel(0, 0, Rgba([255, 255, 255, 255]));
        mask.put_pixel(1, 0, Rgba([0, 0, 0, 255]));
        let fitted = fit_mask_to_source(&png_bytes(mask), &source).expect("ajuste");
        let out = image::load_from_memory(&fitted)
            .expect("leitura")
            .to_rgba8();
        assert_eq!((out.width(), out.height()), (8, 4));
        assert_eq!(out.get_pixel(0, 0)[0], 255);
        assert_eq!(out.get_pixel(7, 3)[0], 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
