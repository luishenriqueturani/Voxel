//! Miniatura para a galeria e para a prévia na janela. A imagem inteira não cabe no canal.

use std::io::Cursor;
use std::path::Path;

use image::DynamicImage;

use crate::ImagingError;
use crate::tensor::has_transparency;

/// Lado maior da prévia na tela. Cabe no IPC e ainda dá para comparar.
pub const UI_PREVIEW_EDGE: u32 = 2048;

/// Miniatura da interface, com o tamanho original da imagem no disco.
pub struct UiPreview {
    pub bytes: Vec<u8>,
    pub jpeg: bool,
    pub transparent: bool,
    pub width: u32,
    pub height: u32,
}

/// Lê a imagem com teto de 2 GiB — o padrão da crate estoura em 4K 4×.
pub(crate) fn load_image(path: &Path) -> Result<DynamicImage, ImagingError> {
    let mut reader = image::ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(2 * 1024 * 1024 * 1024);
    reader.limits(limits);
    Ok(reader.decode()?)
}

/// Reduz a imagem para caber em `edge`×`edge` e devolve um JPEG.
///
/// # Errors
///
/// Falha se o arquivo não for uma imagem ou se o JPEG não puder ser gravado.
pub fn thumbnail_jpeg(path: &Path, edge: u32) -> Result<Vec<u8>, ImagingError> {
    let image = load_image(path)?;
    let thumb = image.thumbnail(edge.max(1), edge.max(1)).into_rgb8();
    let mut bytes = Vec::new();
    DynamicImage::ImageRgb8(thumb)
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Jpeg)?;
    Ok(bytes)
}

/// Miniatura para a janela: JPEG opaco ou PNG com alfa, nunca o arquivo inteiro.
///
/// # Errors
///
/// Falha se o arquivo não for uma imagem suportada.
pub fn preview_for_ui(path: &Path, edge: u32) -> Result<UiPreview, ImagingError> {
    let image = load_image(path)?;
    let width = image.width();
    let height = image.height();
    let transparent = image_has_alpha(&image);
    let thumb = image.thumbnail(edge.max(1), edge.max(1));
    let (bytes, jpeg) = if transparent {
        encode(&thumb, image::ImageFormat::Png)?
    } else {
        encode(&thumb.into_rgb8().into(), image::ImageFormat::Jpeg)?
    };
    Ok(UiPreview {
        bytes,
        jpeg,
        transparent,
        width,
        height,
    })
}

/// O próprio arquivo, se já for PNG ou JPEG e couber em `edge`×`edge`.
///
/// Lê só o cabeçalho; devolve `None` quando a imagem precisa ser reduzida.
///
/// # Errors
///
/// Falha se o arquivo não puder ser lido.
pub fn small_file_for_ui(
    path: &Path,
    edge: u32,
) -> Result<Option<(Vec<u8>, &'static str)>, ImagingError> {
    let reader = image::ImageReader::open(path)?.with_guessed_format()?;
    let mime = match reader.format() {
        Some(image::ImageFormat::Png) => "image/png",
        Some(image::ImageFormat::Jpeg) => "image/jpeg",
        _ => return Ok(None),
    };
    let (width, height) = reader.into_dimensions()?;
    if width > edge || height > edge {
        return Ok(None);
    }
    Ok(Some((std::fs::read(path)?, mime)))
}

impl UiPreview {
    #[must_use]
    pub fn mime(&self) -> &'static str {
        if self.jpeg { "image/jpeg" } else { "image/png" }
    }
}

fn image_has_alpha(image: &DynamicImage) -> bool {
    match image {
        DynamicImage::ImageRgba8(buffer) => has_transparency(buffer),
        DynamicImage::ImageRgba16(_) | DynamicImage::ImageRgba32F(_) => {
            has_transparency(&image.to_rgba8())
        }
        _ => false,
    }
}

fn encode(
    image: &DynamicImage,
    format: image::ImageFormat,
) -> Result<(Vec<u8>, bool), ImagingError> {
    let mut bytes = Vec::new();
    image.write_to(&mut Cursor::new(&mut bytes), format)?;
    Ok((bytes, format == image::ImageFormat::Jpeg))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{preview_for_ui, small_file_for_ui, thumbnail_jpeg};

    #[test]
    fn miniatura_de_png_sai_em_jpeg() {
        let path = PathBuf::from(format!("/tmp/voxel-thumb-{}.png", std::process::id()));
        let image = image::RgbaImage::from_pixel(8, 4, image::Rgba([10, 20, 30, 255]));
        image.save(&path).unwrap();
        let jpeg = thumbnail_jpeg(&path, 2).unwrap();
        let preview = preview_for_ui(&path, 2).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(jpeg.starts_with(&[0xff, 0xd8]));
        assert!(preview.jpeg);
        assert!(!preview.transparent);
        assert_eq!((preview.width, preview.height), (8, 4));
    }

    #[test]
    fn png_transparente_fica_png_na_previa() {
        let path = PathBuf::from(format!("/tmp/voxel-thumb-alfa-{}.png", std::process::id()));
        image::RgbaImage::from_pixel(4, 4, image::Rgba([10, 20, 30, 0]))
            .save(&path)
            .unwrap();
        let preview = preview_for_ui(&path, 4).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(!preview.jpeg);
        assert!(preview.transparent);
        assert!(preview.bytes.starts_with(b"\x89PNG"));
    }

    #[test]
    fn png_pequeno_vai_inteiro_e_o_grande_nao() {
        let path = PathBuf::from(format!(
            "/tmp/voxel-thumb-pequeno-{}.png",
            std::process::id()
        ));
        image::RgbImage::from_pixel(8, 4, image::Rgb([10, 20, 30]))
            .save(&path)
            .unwrap();
        let small = small_file_for_ui(&path, 8).unwrap();
        let big = small_file_for_ui(&path, 4).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(small, Some((bytes, "image/png")));
        assert_eq!(big, None);
    }

    #[test]
    fn arquivo_ausente_falha() {
        let missing = PathBuf::from(format!("/tmp/voxel-thumb-ausente-{}", std::process::id()));
        assert!(thumbnail_jpeg(&missing, 16).is_err());
    }
}
