# Upscale (Upscayl e Real-ESRGAN)

Notas para o plano em `docs/PLANEJAMENTO.md` §4.6. O Upscayl funciona bem nesta máquina; o Voxel não precisa copiar o app inteiro.

## Como o Upscayl faz

A interface (Electron) monta um pedido e dispara o binário `upscayl-ncnn`. Esse binário é Real-ESRGAN no **ncnn**, com GPU via **Vulkan**. Não usa PyTorch nem ROCm.

Três modos no app:

| Modo | Entrada | Observação |
| --- | --- | --- |
| Imagem | um arquivo | saída `nome_upscayl_{escala}x_{modelo}.png` |
| Pasta | diretório | um único processo no diretório; pasta de saída `upscayl_{formato}_{modelo}_{escala}x` |
| Double | a mesma imagem duas vezes | 8× de fato se o modelo for 4×; pesado e fora do recorte do Voxel |

A CLI típica (a mesma família do `realesrgan-ncnn-vulkan`):

```
realesrgan-ncnn-vulkan -i entrada.png -o saida.png -n realesrgan-x4plus -s 4
realesrgan-ncnn-vulkan -i pasta/ -o pasta-saida/ -n realesr-animevideov3-x2 -s 2
```

Outros flags que o Upscayl expõe e o Voxel **não** precisa no primeiro corte: GPU ID, tile size, TTA (8 passes, ~8× mais lento), compressão, largura custom, overwrite, copiar EXIF, modelos custom em pasta solta.

## Escala 2× e 4×

Os modelos padrão do Upscayl são nativos **4×**. A opção 2× (desde o v2.8) em geral **gera em 4× e reduz** a imagem. Só é nativo se o nome do modelo traz `x2` / `2x` (ex.: `realesr-animevideov3-x2`).

Para o Voxel:

- **4×:** modelo nativo `realesrgan-x4plus` (foto) ou `realesr-animevideov3-x4` (ilustração). O `x4plus-anime` fica de fora: o par 2×/4× de ilustração é o mesmo `animevideov3`.
- **2× foto:** 4× + redução (mesmo truque do Upscayl) até existir um `.param`/`.bin` 2× de foto no catálogo.
- **2× anime:** `realesr-animevideov3-x2`, nativo.

## Presets (simples)

Dois eixos bastam. Não é um sistema de estilo do painel de geração.

| Preset | Escala | Modelo |
| --- | --- | --- |
| Foto | 4× | `realesrgan-x4plus` |
| Foto | 2× | `realesrgan-x4plus` e reduzir |
| Anime | 4× | `realesr-animevideov3-x4` |
| Anime | 2× | `realesr-animevideov3-x2` |

São quatro combinações, escolhidas com **Foto / Anime** e **2× / 4×**. Sem TTA, sem double, sem pasta de modelos custom no primeiro corte.

## Licença (decisão)

O app Upscayl e o `upscayl-ncnn` são **AGPL-3.0**. Não entram no Voxel (MIT).

O motor certo é o **[xinntao/Real-ESRGAN-ncnn-vulkan](https://github.com/xinntao/Real-ESRGAN-ncnn-vulkan)** (MIT, ncnn de nihui também MIT): o mesmo tipo de binário que o Upscayl usa, sem o copyleft. Processo filho, como o `sd-cli`.

Pesos `.param` + `.bin` vão no catálogo e na pasta de modelos, com hash e licença visível antes do download. A rede do Real-ESRGAN (BSD) é compatível; conferir cada pacote NCNN no momento de publicar o catálogo.

## Por que não os outros caminhos

| Caminho | Motivo de ficar de fora |
| --- | --- |
| PyTorch Real-ESRGAN no worker 3D | Pesado, puxa o mesmo ROCm que já quebra na RX 7600 |
| img2img do `sd-cli` em resolução maior | Não é super-resolução; alucina e é lento |
| ONNX no `ort` (como o U²-Net) | Dá para CPU, mas o Upscayl brilha no Vulkan; NCNN já é o caminho medido em AMD |

## VRAM e tiles

O ncnn fatia a imagem (`-t`). Tile 0 = automático. Na RX 7600 (8 GB) um 4× de 512→2048 cabe com tile automático na maioria dos casos; se estourar, o Voxel reduz o tile (256, 128) como fallback, no mesmo espírito do retry leve da geração.

O upscale **não** compete com a geração: espera o `sd-cli` soltar a GPU, ou o contrário.

## O que medir na RX 7600 antes de fechar o catálogo

- Tempo e VRAM de 512² → 1024² (2×) e 512² → 2048² (4×) em Foto e Anime.
- Pasta com ~20 PNG.
- Um JPEG com compressão (o x4plus foi treinado para isso).
- PNG com alpha: o ncnn sobe o RGB na rede e o alfa em bicúbico.
