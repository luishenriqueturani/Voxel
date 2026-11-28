//! Padding, recorte e regravação depois do Real-ESRGAN.

use std::path::{Path, PathBuf};

use image::{DynamicImage, RgbImage, RgbaImage};

use super::temp_work;
use crate::ImagingError;
use crate::tensor::has_transparency;
use crate::thumb::load_image;

/// Origem já alinhada ao tile, com o tamanho real para recortar no fim.
pub struct PaddedInput {
    pub path: PathBuf,
    pub orig_w: u32,
    pub orig_h: u32,
    scratch: Option<PathBuf>,
}

impl Drop for PaddedInput {
    fn drop(&mut self) {
        if let Some(path) = &self.scratch {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Alinha a largura e a altura ao tile. Sem isso a última faixa no AMD sai lixo colorido.
///
/// # Errors
///
/// Falha se o arquivo não for imagem.
pub fn prepare_input(source: &Path, tile: u32) -> Result<PaddedInput, ImagingError> {
    let (width, height) = image::image_dimensions(source)?;
    if tile == 0 || tile >= width.max(height) {
        return Ok(PaddedInput {
            path: source.to_path_buf(),
            orig_w: width,
            orig_h: height,
            scratch: None,
        });
    }
    let align = tile;
    let padded_w = align_up(width, align);
    let padded_h = align_up(height, align);
    if padded_w == width && padded_h == height {
        return Ok(PaddedInput {
            path: source.to_path_buf(),
            orig_w: width,
            orig_h: height,
            scratch: None,
        });
    }
    let padded = pad_replicate(&load_image(source)?, padded_w, padded_h);
    let scratch = temp_work(source, &format!("pad{align}"));
    if let Some(parent) = scratch.parent() {
        std::fs::create_dir_all(parent)?;
    }
    padded.save(&scratch)?;
    Ok(PaddedInput {
        path: scratch.clone(),
        orig_w: width,
        orig_h: height,
        scratch: Some(scratch),
    })
}

/// Confere o PNG e corta o padding. Se o deflate estiver quebrado, a crate devolve o erro cru.
///
/// # Errors
///
/// Falha se o arquivo for ilegível, incompleto ou menor que o tamanho pedido.
pub fn finish_upscale(
    output: &Path,
    orig_w: u32,
    orig_h: u32,
    scale: u8,
) -> Result<(), ImagingError> {
    let factor = u32::from(scale);
    let expected_w = orig_w
        .checked_mul(factor)
        .ok_or_else(|| ImagingError::Model("as dimensões estouram na escala pedida".to_owned()))?;
    let expected_h = orig_h
        .checked_mul(factor)
        .ok_or_else(|| ImagingError::Model("as dimensões estouram na escala pedida".to_owned()))?;
    let image = load_image(output)?;
    if image_is_black(&image) {
        return Err(ImagingError::Model(
            "a GPU devolveu uma imagem preta".to_owned(),
        ));
    }
    if image.width() == expected_w && image.height() == expected_h {
        return Ok(());
    }
    if image.width() < expected_w || image.height() < expected_h {
        return Err(ImagingError::Model(
            "a GPU devolveu uma imagem incompleta. Tente 4×.".to_owned(),
        ));
    }
    image.crop_imm(0, 0, expected_w, expected_h).save(output)?;
    Ok(())
}

/// Lê WebP/JPEG/PNG e grava PNG com o encoder da crate — o do ncnn às vezes quebra o deflate.
///
/// # Errors
///
/// Falha se a origem não puder ser lida ou o PNG não puder ser gravado.
pub fn reencode_as_png(source: &Path, dest: &Path) -> Result<(), ImagingError> {
    let image = load_image(source)?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    image.save(dest)?;
    Ok(())
}

fn image_is_black(image: &DynamicImage) -> bool {
    let rgb = image.to_rgb8();
    let width = rgb.width().max(1);
    let height = rgb.height().max(1);
    let step_x = usize::try_from((width / 32).max(1)).unwrap_or(1);
    let step_y = usize::try_from((height / 32).max(1)).unwrap_or(1);
    let mut sum = 0_u64;
    let mut peak = 0_u8;
    let mut count = 0_u64;
    for y in (0..height).step_by(step_y) {
        for x in (0..width).step_by(step_x) {
            let pixel = rgb.get_pixel(x, y).0;
            peak = peak.max(pixel[0].max(pixel[1]).max(pixel[2]));
            sum += u64::from(pixel[0]) + u64::from(pixel[1]) + u64::from(pixel[2]);
            count += 1;
        }
    }
    count > 0 && peak < 8 && sum / count.saturating_mul(3).max(1) < 3
}

pub(super) fn align_up(value: u32, align: u32) -> u32 {
    if align <= 1 {
        return value;
    }
    value.div_ceil(align).saturating_mul(align)
}

fn pad_replicate(image: &DynamicImage, width: u32, height: u32) -> DynamicImage {
    if image.color().has_alpha() {
        let rgba = image.to_rgba8();
        if has_transparency(&rgba) {
            let src_w = rgba.width().max(1);
            let src_h = rgba.height().max(1);
            return DynamicImage::ImageRgba8(RgbaImage::from_fn(width, height, |x, y| {
                *rgba.get_pixel(x.min(src_w - 1), y.min(src_h - 1))
            }));
        }
    }
    let rgb = image.to_rgb8();
    let src_w = rgb.width().max(1);
    let src_h = rgb.height().max(1);
    DynamicImage::ImageRgb8(RgbImage::from_fn(width, height, |x, y| {
        *rgb.get_pixel(x.min(src_w - 1), y.min(src_h - 1))
    }))
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};

    use super::{align_up, finish_upscale, pad_replicate, prepare_input, reencode_as_png};

    #[test]
    fn alinha_para_cima() {
        assert_eq!(align_up(1920, 64), 1920);
        assert_eq!(align_up(1080, 64), 1088);
        assert_eq!(align_up(4320, 384), 4608);
        assert_eq!(align_up(10, 1), 10);
    }

    #[test]
    fn padding_repete_a_borda_e_o_recorte_volta() {
        let dir = std::env::temp_dir().join(format!("voxel-pad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("orig.png");
        RgbaImage::from_fn(5, 3, |x, y| {
            Rgba([
                u8::try_from(x).unwrap_or(0),
                u8::try_from(y).unwrap_or(0),
                9,
                255,
            ])
        })
        .save(&source)
        .unwrap();
        let whole = prepare_input(&source, 8).unwrap();
        assert_eq!(whole.path, source);
        drop(whole);
        let prepared = prepare_input(&source, 4).unwrap();
        assert_eq!((prepared.orig_w, prepared.orig_h), (5, 3));
        let padded = image::open(&prepared.path).unwrap();
        assert_eq!((padded.width(), padded.height()), (8, 4));
        assert!(!padded.color().has_alpha());
        let edge = padded.to_rgb8().get_pixel(7, 3).0;
        assert_eq!(edge, [4, 2, 9]);
        drop(prepared);

        let work = dir.join("up.png");
        pad_replicate(&image::open(&source).unwrap(), 8, 4)
            .resize_exact(16, 8, image::imageops::FilterType::Nearest)
            .save(&work)
            .unwrap();
        finish_upscale(&work, 5, 3, 2).unwrap();
        let cropped = image::open(&work).unwrap();
        assert_eq!((cropped.width(), cropped.height()), (10, 6));

        let webp = dir.join("alt.webp");
        image::open(&source).unwrap().save(&webp).unwrap();
        let png = dir.join("from.webp.png");
        reencode_as_png(&webp, &png).unwrap();
        assert!(png.is_file());

        let alpha = dir.join("alfa.png");
        RgbaImage::from_pixel(5, 3, Rgba([1, 2, 3, 0]))
            .save(&alpha)
            .unwrap();
        let prepared_alpha = prepare_input(&alpha, 4).unwrap();
        let padded_alpha = image::open(&prepared_alpha.path).unwrap();
        assert!(padded_alpha.color().has_alpha());
        drop(prepared_alpha);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn png_truncado_falha_na_leitura() {
        let dir = std::env::temp_dir().join(format!("voxel-png-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("quebrado.png");
        std::fs::write(&path, b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR").unwrap();
        assert!(finish_upscale(&path, 1, 1, 1).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn png_preto_e_recusado() {
        let dir = std::env::temp_dir().join(format!("voxel-png-black-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("preto.png");
        RgbaImage::from_pixel(8, 8, Rgba([0, 0, 0, 255]))
            .save(&path)
            .unwrap();
        let error = finish_upscale(&path, 8, 8, 1).unwrap_err().to_string();
        assert!(error.contains("preta"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
