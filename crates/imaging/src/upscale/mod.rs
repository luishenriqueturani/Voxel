//! Caminhos, escala e argumentos do Real-ESRGAN ncnn.

mod io;

use std::path::{Path, PathBuf};

use image::imageops::FilterType;

use crate::ImagingError;

pub use io::{PaddedInput, finish_upscale, prepare_input, reencode_as_png};

/// Foto ou ilustração.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpscaleStyle {
    Photo,
    Anime,
}

/// Fator pedido na interface: 2×, 4× ou 8× (4× e em seguida 2× nativo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpscaleScale {
    Two,
    Four,
    Eight,
}

/// Segunda passagem, quando o 8× precisa de um 2× nativo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpscalePass {
    pub model_id: &'static str,
    pub model_name: &'static str,
    pub native_scale: u8,
}

/// Como o binário e o pós-processamento devem correr.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpscalePlan {
    pub model_id: &'static str,
    pub model_name: &'static str,
    pub native_scale: u8,
    pub downscale: bool,
    pub extra: Option<UpscalePass>,
}

const NATIVE_2X: UpscalePass = UpscalePass {
    model_id: "realesr-animevideov3-x2",
    model_name: "realesr-animevideov3-x2",
    native_scale: 2,
};

const ANIME_4X: UpscalePass = UpscalePass {
    model_id: "realesr-animevideov3-x4",
    model_name: "realesr-animevideov3-x4",
    native_scale: 4,
};

pub const MAX_OUTPUT_EDGE: u32 = 16_384;

/// Anime usa o par nativo do binário; o 6B cai em SIGSEGV.
#[must_use]
pub fn plan(style: UpscaleStyle, scale: UpscaleScale) -> UpscalePlan {
    match (style, scale) {
        (UpscaleStyle::Photo, UpscaleScale::Two) => photo(true, None),
        (UpscaleStyle::Photo, UpscaleScale::Four) => photo(false, None),
        (UpscaleStyle::Photo, UpscaleScale::Eight) => photo(false, Some(NATIVE_2X)),
        (UpscaleStyle::Anime, UpscaleScale::Two) => pass(NATIVE_2X, None),
        (UpscaleStyle::Anime, UpscaleScale::Four) => pass(ANIME_4X, None),
        (UpscaleStyle::Anime, UpscaleScale::Eight) => pass(ANIME_4X, Some(NATIVE_2X)),
    }
}

fn photo(downscale: bool, extra: Option<UpscalePass>) -> UpscalePlan {
    UpscalePlan {
        model_id: "realesrgan-x4plus",
        model_name: "realesrgan-x4plus",
        native_scale: 4,
        downscale,
        extra,
    }
}

fn pass(first: UpscalePass, extra: Option<UpscalePass>) -> UpscalePlan {
    UpscalePlan {
        model_id: first.model_id,
        model_name: first.model_name,
        native_scale: first.native_scale,
        downscale: false,
        extra,
    }
}

impl UpscaleScale {
    #[must_use]
    pub fn factor(self) -> u8 {
        match self {
            Self::Two => 2,
            Self::Four => 4,
            Self::Eight => 8,
        }
    }

    #[must_use]
    pub fn from_u32(value: u32) -> Option<Self> {
        match value {
            2 => Some(Self::Two),
            4 => Some(Self::Four),
            8 => Some(Self::Eight),
            _ => None,
        }
    }
}

impl UpscaleStyle {
    #[must_use]
    pub fn from_label(value: &str) -> Option<Self> {
        match value {
            "photo" => Some(Self::Photo),
            "anime" => Some(Self::Anime),
            _ => None,
        }
    }
}

/// PNG irmão `{stem}_{fator}x.png`. Se já existir, numera a partir de 2.
#[must_use]
pub fn sibling_upscale(source: &Path, scale: u8) -> PathBuf {
    unique_path(
        source.parent().unwrap_or(Path::new(".")),
        stem_of(source),
        scale,
        false,
    )
}

/// Pasta `upscale_{fator}x` dentro da escolhida.
#[must_use]
pub fn folder_upscale(dir: &Path, scale: u8) -> PathBuf {
    unique_path(dir, "upscale", scale, true)
}

/// Destino de um arquivo: o caminho escolhido, ou o irmão `{stem}_{fator}x.png`.
#[must_use]
pub fn chosen_file_dest(source: &Path, scale: u8, output: Option<&Path>) -> PathBuf {
    let Some(output) = output.filter(|path| !path.as_os_str().is_empty()) else {
        return sibling_upscale(source, scale);
    };
    if output.is_dir() {
        return unique_path(output, stem_of(source), scale, false);
    }
    if output == source {
        return sibling_upscale(source, scale);
    }
    output.to_path_buf()
}

/// Pasta de saída: a escolhida, ou `upscale_{fator}x` ao lado da origem.
#[must_use]
pub fn chosen_folder_dest(source: &Path, scale: u8, output: Option<&Path>) -> PathBuf {
    output
        .filter(|path| !path.as_os_str().is_empty())
        .map_or_else(|| folder_upscale(source, scale), Path::to_path_buf)
}

/// PNG temporário da passagem 4× quando o pedido é 2× foto.
#[must_use]
pub fn temp_native(source: &Path) -> PathBuf {
    temp_work(source, "4x")
}

/// Arquivo de trabalho `.stem_voxel_{tag}.png` ao lado da origem.
#[must_use]
pub fn temp_work(source: &Path, tag: &str) -> PathBuf {
    temp_work_with(source, tag, "png")
}

/// Arquivo de trabalho com extensão escolhida (png, webp, jpg).
#[must_use]
pub fn temp_work_with(source: &Path, tag: &str, ext: &str) -> PathBuf {
    let parent = source.parent().unwrap_or(Path::new("."));
    parent.join(format!(".{}_voxel_{tag}.{ext}", stem_of(source)))
}

/// Monta a linha de comando do `realesrgan-ncnn-vulkan`.
#[must_use]
pub fn command_args(
    input: &Path,
    output: &Path,
    model_name: &str,
    models_dir: &Path,
    scale: u8,
    tile: u32,
) -> Vec<String> {
    vec![
        "-i".to_owned(),
        input.display().to_string(),
        "-o".to_owned(),
        output.display().to_string(),
        "-n".to_owned(),
        model_name.to_owned(),
        "-s".to_owned(),
        scale.to_string(),
        "-m".to_owned(),
        models_dir.display().to_string(),
        "-t".to_owned(),
        tile.to_string(),
        "-j".to_owned(),
        "1:1:1".to_owned(),
        "-f".to_owned(),
        output_format(output).to_owned(),
    ]
}

fn output_format(output: &Path) -> &'static str {
    match output
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("jpg" | "jpeg") => "jpg",
        Some("webp") => "webp",
        _ => "png",
    }
}

/// Lista PNG/JPEG/WebP no primeiro nível da pasta.
///
/// # Errors
///
/// Falha se a pasta não puder ser lida.
pub fn list_images(dir: &Path) -> Result<Vec<PathBuf>, ImagingError> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_image_file(path))
        .collect();
    files.sort();
    Ok(files)
}

#[must_use]
pub fn is_image_file(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|value| value.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "webp")
    )
}

/// Recusa escala que geraria um lado maior que [`MAX_OUTPUT_EDGE`].
///
/// # Errors
///
/// Falha se o arquivo não for imagem ou se o resultado passar do teto.
pub fn fits_output(path: &Path, scale: u8) -> Result<(), ImagingError> {
    let (width, height) = image::image_dimensions(path)?;
    output_size(width, height, scale).map(|_| ())
}

/// Dimensões do PNG de saída, ou erro se passar do teto.
///
/// # Errors
///
/// Falha se a multiplicação estourar ou se o lado maior passar de [`MAX_OUTPUT_EDGE`].
pub fn output_size(width: u32, height: u32, scale: u8) -> Result<(u32, u32), ImagingError> {
    let factor = u32::from(scale);
    let out_w = width.saturating_mul(factor);
    let out_h = height.saturating_mul(factor);
    if (width != 0 && out_w / factor != width) || (height != 0 && out_h / factor != height) {
        return Err(ImagingError::Model(
            "as dimensões desta imagem estouram na escala pedida".to_owned(),
        ));
    }
    if out_w.max(out_h) > MAX_OUTPUT_EDGE {
        return Err(ImagingError::Model(format!(
            "o resultado sairia {out_w}×{out_h}. O lado maior passa de {MAX_OUTPUT_EDGE} px. Tente 4× ou uma imagem menor."
        )));
    }
    Ok((out_w, out_h))
}

/// Reduz à metade (4× nativo → 2× pedido).
///
/// # Errors
///
/// Falha se a imagem não puder ser lida ou gravada.
pub fn halve_png(source: &Path, dest: &Path) -> Result<(), ImagingError> {
    let image = crate::thumb::load_image(source)?;
    let width = (image.width() / 2).max(1);
    let height = (image.height() / 2).max(1);
    let resized = image.resize_exact(width, height, FilterType::Lanczos3);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    resized.save(dest)?;
    Ok(())
}

/// Tiles de pasta e fallback. O 0 do binário é automático e no RADV cai por sinal.
pub const TILE_RETRY: [u32; 3] = [512, 384, 256];

/// Tiles da segunda passagem 8×, quando a entrada já é 4×.
pub const TILE_TIGHT: [u32; 3] = [512, 384, 256];

/// Acima disto um único tile estoura a VRAM; Full HD 4× (7680) ainda cabe.
const WHOLE_OUTPUT_EDGE: u32 = 8_192;

/// Quantos tiles o ncnn usa com este `-t`. O percentual no stderr avança um por tile.
#[must_use]
pub fn tile_count(width: u32, height: u32, tile: u32) -> u32 {
    if tile == 0 || tile >= width.max(height).max(1) {
        return 1;
    }
    width
        .max(1)
        .div_ceil(tile)
        .saturating_mul(height.max(1).div_ceil(tile))
}

/// `tile_count` lendo o cabeçalho da imagem.
#[must_use]
pub fn tile_count_for(path: &Path, tile: u32) -> u32 {
    let (width, height) = image::image_dimensions(path).unwrap_or((1, 1));
    tile_count(width, height, tile)
}

/// Lista de tiles. Full HD em 4× vai num tile só (sem emenda); se sair preto, cai para 512/384/256.
#[must_use]
pub fn tile_attempts(width: u32, height: u32, scale: u8, tight: bool) -> Vec<u32> {
    let long = width.max(height).max(32);
    let out = long.saturating_mul(u32::from(scale));
    let mut tiles = Vec::new();
    if !tight && out <= WHOLE_OUTPUT_EDGE {
        tiles.push(long);
    }
    let series: &[u32] = if tight { &TILE_TIGHT } else { &TILE_RETRY };
    for tile in series {
        if *tile < long && !tiles.contains(tile) {
            tiles.push(*tile);
        }
    }
    if tiles.is_empty() {
        tiles.push(long.clamp(32, 256));
    }
    tiles
}

/// Tiles para um arquivo (Full HD inteiro) ou os de pasta.
#[must_use]
pub fn tiles_for_path(path: &Path, scale: u8, tight: bool) -> Vec<u32> {
    if path.is_dir() {
        return if tight {
            TILE_TIGHT.to_vec()
        } else {
            TILE_RETRY.to_vec()
        };
    }
    let (width, height) = image::image_dimensions(path).unwrap_or((512, 512));
    tile_attempts(width, height, scale, tight)
}

#[must_use]
pub fn output_is_heavy(path: &Path, scale: u8, tight: bool) -> bool {
    if tight {
        return true;
    }
    let Ok((width, height)) = image::image_dimensions(path) else {
        return false;
    };
    width.max(height).saturating_mul(u32::from(scale)) > WHOLE_OUTPUT_EDGE
}

#[must_use]
pub fn looks_like_oom(detail: &str) -> bool {
    let text = detail.to_ascii_lowercase();
    text.contains("out of memory")
        || text.contains("out_of_device_memory")
        || text.contains("memory limit exceeded")
        || text.contains("failed to allocate")
        || text.contains("vkallocate")
}

#[must_use]
pub fn looks_like_crash(detail: &str) -> bool {
    let text = detail.to_ascii_lowercase();
    text.contains("sigsegv")
        || text.contains("sigabrt")
        || text.contains("sigkill")
        || text.contains("sinal: 11")
        || text.contains("sinal: 6")
        || text.contains("sinal: 9")
        || text.contains("falhou (sinal)")
}

#[must_use]
pub fn looks_like_corrupt(detail: &str) -> bool {
    let text = detail.to_ascii_lowercase();
    text.contains("corrupt deflate")
        || text.contains("invaliddistancecode")
        || text.contains("invalid distance")
        || text.contains("format error decoding png")
        || text.contains("unexpected eof")
        || text.contains("truncated")
        || text.contains("imagem incompleta")
        || text.contains("arquivo inválido")
}

#[must_use]
pub fn looks_like_blank(detail: &str) -> bool {
    detail.to_ascii_lowercase().contains("imagem preta")
}

fn stem_of(path: &Path) -> &str {
    path.file_stem()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("imagem")
}

fn unique_path(parent: &Path, stem: &str, scale: u8, directory: bool) -> PathBuf {
    for index in 1..=999 {
        let name = if directory {
            if index == 1 {
                format!("{stem}_{scale}x")
            } else {
                format!("{stem}_{scale}x_{index}")
            }
        } else if index == 1 {
            format!("{stem}_{scale}x.png")
        } else {
            format!("{stem}_{scale}x_{index}.png")
        };
        let candidate = parent.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    if directory {
        parent.join(format!("{stem}_{scale}x_999"))
    } else {
        parent.join(format!("{stem}_{scale}x_999.png"))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use image::{Rgba, RgbaImage};

    use super::{
        UpscaleScale, UpscaleStyle, chosen_file_dest, chosen_folder_dest, command_args,
        folder_upscale, halve_png, is_image_file, list_images, looks_like_blank,
        looks_like_corrupt, looks_like_crash, looks_like_oom, output_size, plan, sibling_upscale,
        tile_attempts, tile_count,
    };

    #[test]
    fn foto_2x_usa_x4plus_e_reduz() {
        let two = plan(UpscaleStyle::Photo, UpscaleScale::Two);
        assert_eq!(two.model_name, "realesrgan-x4plus");
        assert!(two.downscale);
        assert_eq!(two.native_scale, 4);
        let anime = plan(UpscaleStyle::Anime, UpscaleScale::Two);
        assert_eq!(anime.model_id, "realesr-animevideov3-x2");
        assert!(!anime.downscale);
        assert_eq!(anime.native_scale, 2);
        assert_eq!(
            plan(UpscaleStyle::Anime, UpscaleScale::Four).model_id,
            "realesr-animevideov3-x4"
        );
        let eight = plan(UpscaleStyle::Photo, UpscaleScale::Eight);
        let extra = eight.extra.expect("8× tem segunda passagem");
        assert_eq!(extra.model_id, "realesr-animevideov3-x2");
        assert_eq!(extra.native_scale, 2);
        assert_eq!(UpscaleScale::Eight.factor(), 8);
        assert_eq!(UpscaleScale::from_u32(3), None);
        assert_eq!(UpscaleStyle::from_label("foto"), None);
        assert_eq!(UpscaleStyle::from_label("photo"), Some(UpscaleStyle::Photo));
    }

    #[test]
    fn irmao_e_pasta_nao_sobrescrevem() {
        let dir = std::env::temp_dir().join(format!("voxel-upscale-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("sprite.png");
        std::fs::write(&source, b"x").unwrap();
        let first = sibling_upscale(&source, 2);
        assert!(first.ends_with("sprite_2x.png"));
        std::fs::write(&first, b"x").unwrap();
        assert!(sibling_upscale(&source, 2).ends_with("sprite_2x_2.png"));
        let folder = folder_upscale(&dir, 4);
        assert!(folder.ends_with("upscale_4x"));
        std::fs::create_dir_all(&folder).unwrap();
        assert!(folder_upscale(&dir, 4).ends_with("upscale_4x_2"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn destino_escolhido_nao_cai_no_irmao() {
        let dir = std::env::temp_dir().join(format!("voxel-upscale-dest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("sprite.png");
        std::fs::write(&source, b"x").unwrap();
        let dest = dir.join("saida.png");
        assert_eq!(chosen_file_dest(&source, 4, Some(dest.as_path())), dest);
        assert_eq!(
            chosen_file_dest(&source, 4, Some(source.as_path())),
            dir.join("sprite_4x.png")
        );
        assert_eq!(
            chosen_file_dest(&source, 2, Some(dir.as_path())),
            dir.join("sprite_2x.png")
        );
        let pasta = dir.join("ampliadas");
        assert_eq!(chosen_folder_dest(&dir, 2, Some(pasta.as_path())), pasta);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn oito_vezes_em_4k_passa_do_teto() {
        assert_eq!(output_size(1920, 1080, 8).unwrap(), (15_360, 8_640));
        assert!(output_size(3840, 2160, 4).is_ok());
        let err = output_size(3840, 2160, 8).unwrap_err().to_string();
        assert!(err.contains("30720"));
        assert!(err.contains("16384"));
    }

    #[test]
    fn args_levam_modelo_tile_e_png() {
        let args = command_args(
            Path::new("/in.png"),
            Path::new("/out.png"),
            "realesrgan-x4plus",
            Path::new("/models"),
            4,
            0,
        );
        assert!(
            args.windows(2)
                .any(|pair| pair == ["-n", "realesrgan-x4plus"])
        );
        assert!(args.windows(2).any(|pair| pair == ["-s", "4"]));
        assert!(args.windows(2).any(|pair| pair == ["-t", "0"]));
        assert!(args.windows(2).any(|pair| pair == ["-j", "1:1:1"]));
        assert!(args.windows(2).any(|pair| pair == ["-f", "png"]));
        let jpg = command_args(
            Path::new("/in.png"),
            Path::new("/out.jpg"),
            "realesrgan-x4plus",
            Path::new("/models"),
            4,
            384,
        );
        assert!(jpg.windows(2).any(|pair| pair == ["-f", "jpg"]));
        assert!(looks_like_oom("vkAllocateMemory OUT_OF_DEVICE_MEMORY"));
        assert!(looks_like_oom("imagem: Memory limit exceeded"));
        assert!(!looks_like_oom("fopen failed"));
        assert!(looks_like_crash(
            "realesrgan falhou (sinal: 11 (SIGSEGV))\n[0 AMD Radeon RX 7600"
        ));
        assert!(!looks_like_crash("fopen failed"));
        assert_eq!(tile_attempts(1920, 1080, 4, false)[0], 1920);
        assert_eq!(tile_attempts(7680, 4320, 2, true)[0], 512);
        assert_eq!(tile_count(1920, 1080, 1920), 1);
        assert_eq!(tile_count(1920, 1080, 512), 12);
        assert!(looks_like_blank("a GPU devolveu uma imagem preta"));
        assert!(looks_like_corrupt(
            "imagem: Format error decoding Png: Corrupt deflate stream. InvalidDistanceCode"
        ));
        assert!(!looks_like_corrupt("fopen failed"));
        assert!(is_image_file(Path::new("a.PNG")));
        assert!(!is_image_file(Path::new("a.txt")));
    }

    #[test]
    fn reduz_a_metade_e_lista_so_imagens() {
        let dir = std::env::temp_dir().join(format!("voxel-halve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("orig.png");
        RgbaImage::from_pixel(8, 4, Rgba([10, 20, 30, 255]))
            .save(&source)
            .unwrap();
        let dest = dir.join("half.png");
        halve_png(&source, &dest).unwrap();
        let out = image::open(&dest).unwrap();
        assert_eq!(out.width(), 4);
        assert_eq!(out.height(), 2);
        std::fs::write(dir.join("nota.txt"), b"x").unwrap();
        let listed = list_images(&dir).unwrap();
        assert_eq!(listed.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
