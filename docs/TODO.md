# Voxel — TODO

Tarefas organizadas pelas fases do [planejamento](PLANEJAMENTO.md). As referências entre parênteses (ex.: §6.3) apontam para as seções do planejamento.

**Regras para todas as tarefas:**

- Uma tarefa só está concluída quando tem **testes unitários** cobrindo o código que desenvolvemos (§11) e o CI está verde.
- Todo texto da interface passa pelo i18n (pt-BR e en).
- Erros sempre geram log (§8); nada falha em silêncio.

Legenda: `[ ]` pendente · `[x]` concluída · `[~]` em andamento

---

## Fase 0 — Fundação

### Repositório e ferramentas

- [x] Criar estrutura do monorepo (`apps/desktop`, `crates/`, `workers/python`, `workers/sdcpp`, `protocol/`, `catalog/`) (§7.7)
- [x] Inicializar app Tauri 2 com React + TypeScript + Vite em `apps/desktop` (gerenciador de pacotes: bun)
- [x] Configurar workspace Cargo com os crates `hardware`, `queue`, `models`, `imaging`, `logging`, `protocol`
- [x] Inicializar projeto Python em `workers/python` com `uv` (`pyproject.toml` + `uv.lock`, Python 3.12)
- [x] Criar comando único de build e tarefas comuns (Makefile): `install`, `dev`, `build`, `test`, `lint`, `fmt`, `fmt-check`, `clean` (§12.3)
- [x] Atualizar `.gitignore` (target, node_modules, .venv, builds do sd.cpp, modelos)

### Qualidade de código

- [x] Rust: `rustfmt` + `clippy` com avisos como erro
- [x] TypeScript: Biome (lint + formatação) e `tsc` estrito
- [x] Python: `ruff` (lint + formatação) e `mypy` estrito
- [x] Hooks de pré-commit rodando formatação e lint
- [x] Definir padrão Conventional Commits (documentar no README e validar no hook `commit-msg`)

### Testes e CI

- [x] Configurar Vitest + Testing Library no frontend
- [x] Configurar `cargo test` / `cargo-nextest`, `mockall` e `insta` no Rust
- [x] Configurar pytest + `pytest-mock` no worker Python
- [x] Configurar relatório de cobertura nas três linguagens com mínimo de 80% por camada (`make coverage`)
- [x] Configurar E2E com WebdriverIO + `tauri-driver` (`make e2e`)
- [x] Workflow do GitHub Actions (Linux): formatação → lint → testes unitários com cobertura → E2E → build (§12.2)
- [x] Adicionar a etapa de testes de contrato ao CI quando o protocolo existir

### Interface base

- [x] Configurar Tailwind CSS e componentes com Radix (popover)
- [x] Configurar i18next com pt-BR e en, e troca de idioma em tempo de execução
- [x] Layout principal: painel esquerdo, área principal e barra de status (§3.1)
- [x] Painel esquerdo estático: prompt, prompt negativo recolhível, seleção de modelo, botão ⚙, opção 2D/3D, botão Gerar, lista de recentes (§3.2)
- [x] Menu nativo do Tauri com todos os menus e itens (ainda sem ação onde não houver funcionalidade) (§3.4)
- [x] Atalho `Ctrl+Enter` para gerar
- [x] Tema claro/escuro
- [x] Tela de configurações com as seções vazias (Geral, Hardware, Modelos, Ambiente 3D, Execução, Logs) (§3.5)

### Core e persistência

- [x] Resolver diretórios XDG (`~/.config/voxel`, `~/.local/share/voxel`, `~/.local/state/voxel`, `~/.cache/voxel`) (§10)
- [x] Banco SQLite com sistema de migrações
- [x] Leitura/gravação de configurações do usuário

### Logs e erros (§8)

- [x] Log geral do app com `tracing`, rotativo por dias
- [x] Arquivo de log por erro com mensagem, código de saída/sinal, últimas linhas de stdout/stderr, parâmetros do job, backend, modelo e resumo do hardware (§8.1)
- [x] Captura contínua de stdout/stderr dos processos filhos
- [x] Classificador de erros baseado em padrões, como tabela de dados (§8.3)
  - [x] Usar o log do InvokeAI (§6.2) como fixture de teste
- [x] Modal de erro: resumo em linguagem simples, log rolável, Copiar, Abrir arquivo de log, Abrir diagnóstico (§8.2)

### Protocolo e workers

- [x] Decidir protocolo core ↔ worker (HTTP/WebSocket local vs. stdio JSON-RPC) e registrar no planejamento (§7.4)
- [x] Escrever esquema do protocolo (OpenAPI/JSON Schema) e gerar tipos em Rust, TypeScript e Python
- [x] Interfaces de backend: `ImageBackend`, `MeshBackend`, `BackgroundRemover`, `MeshPostProcess` (§7.5)
- [x] Supervisor de workers no core: iniciar, autenticar com token, monitorar, detectar saída/sinal, reiniciar
- [x] Worker falso (mock) que devolve imagens/malhas de exemplo e progresso simulado (§11.2)
- [x] Worker falso capaz de simular falhas: abortar com sinal 6, imprimir `HSA_STATUS_ERROR_INVALID_ISA`, falta de memória
- [x] Testes de contrato entre core e workers

---

## Fase 1 — Pesquisa de compatibilidade

> Pode rodar em paralelo com a fase 0. O resultado de cada item é registrado em `docs/pesquisa/` e alimenta o catálogo e os perfis.

### 2D

- [ ] Compilar stable-diffusion.cpp com Vulkan e testar na RX 7600 (SD 1.5, SDXL, Flux quantizado)
- [ ] Compilar stable-diffusion.cpp com ROCm e comparar com Vulkan na RX 7600
- [x] Testar stable-diffusion.cpp em CPU
- [x] Verificar suporte a img2img, inpainting e padding circular (texturas tileáveis) no stable-diffusion.cpp
- [x] Verificar se é possível salvar latentes e decodificar separadamente

### Caso RX 7600 / ROCm (§6.2, §6.3)

- [x] Reproduzir o crash do VAE decode com PyTorch + ROCm puro e `HSA_OVERRIDE_GFX_VERSION=11.0.0`
- [x] Verificar se há build de PyTorch/ROCm com suporte nativo a `gfx1102` (sem override)
- [x] Validar mitigações: desligar kernels assembly da MIOpen, desligar MIOpen no PyTorch, VAE em tiles, VAE em fp32, VAE na CPU
- [x] Documentar a combinação de variáveis de ambiente que funciona e sua perda de desempenho

### 3D

- [x] Testar TripoSR na RX 7600 (ROCm e CPU)
- [x] Testar Stable Fast 3D na RX 7600 (ROCm e CPU)
- [x] Avaliar Hunyuan3D 2.x mini, TRELLIS e InstantMesh quanto à dependência de CUDA
- [ ] Testar em NVIDIA, se houver acesso

### Auxiliares

- [x] Testar remoção de fundo via ONNX Runtime (crate `ort`) em CPU com BiRefNet e U²-Net/IS-Net
- [x] Avaliar bibliotecas de decimação de malha (`meshoptimizer`, `trimesh`, `pymeshlab`)

### Consolidação

- [x] Medir VRAM, RAM e tempo de cada combinação modelo + backend
- [x] Preencher a tabela de perfis de hardware (§6.6)
- [x] Verificar licenças dos modelos candidatos
- [x] Definir os modelos e backends do MVP

---

## Fase 2 — MVP

### Detecção de hardware (§6.5)

- [x] Coletar distribuição, kernel e versão do driver (Mesa/AMDGPU, NVIDIA)
- [x] Coletar CPU (núcleos, AVX2/AVX-512), RAM total/disponível e espaço em disco
- [x] Enumerar GPUs via Vulkan: fabricante, modelo, VRAM
- [x] Detectar ISA real da GPU AMD (`rocminfo`) e presença de ROCm/CUDA (NVML)
- [x] Função pura "hardware → perfil" (§6.6), testada com vários cenários (RX 7600, RX 7900, GTX 1060, RTX 4070, Intel Arc, só CPU)
- [x] Na abertura, avisar power limit de 300 W se a GPU estiver na lista do conector 12V-2x6 (§6.9): RTX 3090 Ti, 4080, 4090, 5070 Ti, 5080, 5090, RTX PRO 6000 e RX 9070 XT. Não avisar quando o teto vigente já for de 300 W ou menos

### Setup inicial

- [x] Tela de boas-vindas com progresso do setup
- [x] Teste real de cada backend candidato: geração mínima completa, com VAE decode em fp16, em processo isolado (§6.3)
- [x] Ordem de fallback entre backends (§6.4)
- [x] Memória de compatibilidade local: registrar e evitar combinações que quebraram (§6.3)
- [x] Sugestão de modelos iniciais com tamanho e licença
- [x] Geração de teste ponta a ponta ao final do setup
- [x] Modo avançado para sobrescrever escolhas

### Worker stable-diffusion.cpp

- [x] Build do stable-diffusion.cpp com Vulkan integrado ao comando de build
- [x] Adaptador do worker implementando `ImageBackend` (txt2img)
- [x] Progresso em tempo real e prévia da imagem
- [x] Cancelamento de geração
- [ ] Salvar latentes antes do decode e refazer só o decode com fallback em caso de crash (§6.3)
- [x] Opção nas configurações para trocar de backend, com "voltar ao recomendado" no modal de erro (§6.4)

### Gerenciador de modelos (§9.4)

- [x] Formato do catálogo de modelos (JSON versionado) e primeiros modelos cadastrados
- [x] Download retomável com progresso e verificação de hash
- [x] Token do Hugging Face para modelos com acesso restrito
- [x] Cálculo do selo de compatibilidade (Compatível / Com ressalvas / Incompatível) com motivo
- [x] Ocultar incompatíveis por padrão, com opção "mostrar modelos incompatíveis"
- [x] Aviso e confirmação explícita ao baixar modelo incompatível
- [x] Exibir licença antes do download
- [x] Importar modelo local (`.safetensors`/`.gguf`) com identificação da arquitetura pelos metadados e estimativa de compatibilidade
- [x] Remover modelos e abrir pasta de modelos

### Geração 2D

- [x] Ligar o painel esquerdo ao worker: prompt, prompt negativo, modelo, parâmetros do ⚙
- [x] Parâmetros padrão vindos do perfil de hardware
- [x] Visualizador 2D: zoom, salvar, copiar, regerar com mesma seed
- [x] Salvar saídas na estrutura de pastas (§10) com `metadados.json` e metadados embutidos no PNG
- [x] Barra de status com GPU, backend, VRAM, CPU, RAM e temperaturas de CPU e GPU

### Remoção de fundo

- [x] `BackgroundRemover` no core via ONNX Runtime em CPU
- [x] Remover fundo de imagem gerada ou aberta do disco (Arquivo → Abrir imagem para edição)
- [x] Pré-visualização da transparência e export PNG transparente
- [x] Ação "Remover fundo" no visualizador e no menu Editar

### Histórico e galeria

- [x] Lista de prompts recentes no painel, com clique para recarregar prompt e parâmetros
- [x] Busca e fixação (★) de favoritos nos recentes
- [x] Galeria simples com as gerações

---

## Fase 3 — 1.0, parte 1: edição e 3D

### Edição de imagem (§4.2)

- [x] Img2img com controle de intensidade
- [x] Editor de máscara com pincel (tamanho, borracha, desfazer)
- [x] Inpainting usando a máscara
- [x] Texturas tileáveis (padding circular)
- [x] Pré-visualização de textura em mosaico 3×3

### Ambiente Python (§7.3)

- [x] Instalação via `uv` de Python isolado e venv na pasta de dados do app
- [x] Instalação do PyTorch na variante certa (CUDA, ROCm ou CPU) conforme o hardware
- [x] Aplicação das variáveis de ambiente validadas na fase 1 ao iniciar o worker
- [x] Gatilhos de intenção 3D: opção 3D no painel, "Gerar 3D" em item de fluxo, template com 3D, download de modelo 3D, "enviar para 3D"
- [x] Instalação em segundo plano com progresso e tamanho na barra de status
- [x] Gerações 3D pedidas durante a instalação aguardam o ambiente em vez de falhar
- [x] Teste real do ambiente ao final da instalação
- [x] Seção "Ambiente 3D" nas configurações: estado, reinstalar, remover

### Worker Python e 3D

- [x] Servidor do worker Python (FastAPI) seguindo o protocolo
- [x] Adaptador do primeiro modelo imagem → 3D implementando `MeshBackend`
- [x] Remoção de fundo automática antes do 3D
- [x] Descarregar o modelo 2D da VRAM antes da etapa 3D
- [x] Modo 3D do painel: texto → imagem → 3D
- [x] 3D a partir de imagem existente (arrastar para o painel e "enviar para 3D")
- [x] Export GLB e OBJ

### Visualizador 3D

- [x] Viewer com `react-three-fiber`: orbitar, zoom, wireframe, textura
- [x] Exibir contagem de polígonos

### Busca no Hugging Face

Os modelos medidos do catálogo ficam no topo, como recomendados. O restante é para experimentar: o selo é "não medido".

- [x] Seção "Recomendados" no gerenciador com os modelos do catálogo medido
- [x] Busca na API do Hugging Face por nome, mostrando nome, tamanho e licença de cada arquivo
- [x] Selo "não medido" nesses resultados, fora do filtro de incompatíveis
- [x] Escolher o arquivo `.safetensors` ou `.gguf` quando o repositório tiver mais de um
- [x] Download do resultado com retomada, hash quando o Hub informar, e o token já gravado se o repositório for restrito
- [x] Licença e aviso de que o modelo não foi medido neste computador antes de confirmar o download
- [x] Depois de baixado, ler a arquitetura do cabeçalho e estimar a compatibilidade pelo tamanho, como na importação local

### Pós-processamento 3D opcional (§4.3)

- [x] Opção desligada por padrão nas configurações do modelo 3D
- [x] Decimação com alvo de triângulos configurável
- [x] Redimensionar texturas (512 / 1024 / 2048)
- [x] Centralizar, normalizar escala e pivô no chão
- [x] Export FBX
- [x] Preservar o arquivo original e salvar o otimizado ao lado

### Entrada do 3D

Hoje o modo 3D encadeia texto, uma imagem e a malha. "Enviar para 3D" manda a imagem da vez sem perguntar. O TripoSR e o Stable Fast 3D, modelos medidos, recebem uma vista. O InstantMesh fundiria vários ângulos, mas não rodou nesta máquina: o ponto de entrada pede um rasterizador da NVIDIA (`docs/pesquisa/3d-modelos.md`).

A geração 3D passa a ter duas origens.

- **Texto.** Gera a quantidade de imagens pedida e para. A malha não começa sozinha.
- **Imagens.** Aceita mais de uma vista: as recém-geradas, as arrastadas e as abertas do disco.

Os dois caminhos abrem a mesma seleção antes da malha. Dá para marcar o que entra, reordenar e indicar a vista principal. Cancelar volta às imagens e não gera malha. "Enviar para 3D", depois de uma geração 2D, abre essa seleção.

Com o modelo atual, a reconstrução usa a vista principal. As outras imagens vão para a pasta do resultado, junto da malha, e a seleção deixa isso explícito. Quando um modelo multi-vista for medido nesta máquina, a mesma lista vira a entrada dele.

- [x] Duas origens no modo 3D: texto ou imagens
- [x] Texto gera as imagens pedidas e abre a seleção; a malha espera a confirmação
- [x] "Enviar para 3D" abre a mesma seleção em vez de iniciar a malha
- [x] Seleção com uma ou várias imagens, ordem ajustável e uma vista principal
- [x] Incluir imagens do disco, arrastadas e as da geração atual
- [x] Cancelar a seleção não gera malha
- [x] O pedido de malha aceita a lista; o TripoSR reconstrói a vista principal
- [x] As demais vistas são copiadas para a pasta do resultado
- [x] A seleção explica que o modelo atual usa uma vista e guarda as outras
- [x] Modelo multi-vista, quando medido nesta máquina, recebe a lista inteira

### Ajustes do uso diário

Uma semana de uso. O Voltar das configurações está no cabeçalho do conteúdo e some quando a página rola; no monitor largo esse canto fica longe da mão, que descansa na esquerda. A lista de recentes troca o prompt em edição no clique e a consulta para em 30. O seletor só lista arquivo reconhecido como imagem. O SHA-256 depois do download lê o arquivo inteiro sem contar o progresso.

- [x] Botão Voltar fixo no topo do menu de configurações, em todas as categorias e fora da rolagem
- [x] Imagem de referência no painel: escolher um arquivo do disco e gerar a partir dele, com a força que a edição já usa
- [x] Descrição curta ao passar o mouse ou focar cada opção de edição (Nova, Variar, Pintar, Textura). Variar é a que parte da imagem atual
- [x] A coluna da esquerda rola só a lista de prompts recentes; prompt, modelo e Gerar permanecem na tela
- [x] Botão no fim da lista para trazer o restante dos prompts, na própria lista
- [x] Clique num recente abre um modal com o prompt, o negativo, os parâmetros e as imagens salvas. Repetir aplica no painel. Fechar deixa intacto o texto que está sendo escrito
- [x] Barra de status nomeia o backend da geração de imagem: Vulkan, ROCm, CUDA ou CPU
- [x] Na tela de modelos, a lista de baixados e a pesquisa rolam cada uma no seu quadro
- [x] Progresso da verificação de integridade, em bytes lidos sobre o tamanho do arquivo
- [x] Todo modelo instalado aparece no seletor, com arquitetura desconhecida ou não
- [x] Sem preset para o arquivo, um modal pergunta a família e os parâmetros antes de gerar. Os modelos já medidos continuam saindo configurados, e o mesmo modal altera esse preset

### Retorno entre o clique em Gerar e o primeiro passo

No Qwen, no Moss e na Omni o clique em Gerar deixa a interface parada dezenas de segundos: sobe o worker, lê dezenas de GB, aplica LoRA, recode o tokenizer e só então o prompt. O “Preparando o prompt” só entra quando o motor já avisou o passo; até lá não há o que acompanhar. Nos modelos pesados isso piora.

Fazer logo em seguida. Mostrar o que está acontecendo em cada fase (abrir o modelo, carregar tensores, preparar o prompt, amostrar), com texto e progresso, não só o passo N de M.

- [x] Indicativo no visualizador (e na barra de status) desde o clique em Gerar até o primeiro passo da imagem
- [x] Fases nomeadas: abrir o motor, carregar o modelo, preparar o prompt, amostrar. Qwen/Moss/Omni passam muito tempo nas duas do meio
- [x] O mesmo retorno na edição (variar / pintar), não só no txt2img

### Navegação: Voltar e logo

Nas telas extras (fila, fluxos, templates, configurações) o Voltar chama a área de trabalho, então quem veio da fila a partir de Gerenciar fluxos perde a tela anterior. O logo do app (`apps/desktop/src/assets/logo.png`) ainda não aparece nesses cabeçalhos.

- [x] Voltar retorna à tela imediatamente anterior (histórico de navegação), não sempre à área de trabalho
- [x] Logo do app ao lado do Voltar; clique no logo abre a tela inicial (área de trabalho)

---

## Fase 4 — 1.0, parte 2: fluxos

### Templates (§5.2)

- [x] Modelo de dados do template: texto base com `{prompt}`, negativo, modelos 2D/3D, parâmetros, pós-processamento
- [x] Biblioteca de templates: criar, duplicar, renomear, excluir (Fluxos → Gerenciar templates)
- [x] Montagem do prompt final a partir do template + item

### Editor de fluxos (§5.3, §5.4)

- [x] Criar, abrir, salvar fluxos (menu Arquivo)
- [x] Adicionar, remover e reordenar itens
- [x] Por item: prompt, quantidade de imagens, modo 3D
- [x] 3D desmarcado por padrão com várias imagens, com confirmação ao marcar "Todas"
- [x] Modos 3D: Não / Todas / Escolher depois
- [x] Sobrescrever qualquer parâmetro do template por item

### Fila de execução (§5.5, §5.6)

- [x] Fila persistida no SQLite, com retomada após fechar o app ou reiniciar o PC
- [x] Execução intercalada: imagens do item → 3D do item → próximo item
- [x] Falha isolada: marcar item como falho, gravar log e seguir
- [x] Erros da fila não abrem modal; ficam acumulados para o relatório
- [x] Retry automático com configurações mais leves em falta de VRAM
- [x] Tentar novamente itens falhos ao final
- [x] Pausar, retomar, cancelar e reordenar pendentes
- [x] Impedir suspensão do sistema durante a fila (`systemd-inhibit`/D-Bus)
- [x] Ação ao terminar a fila: nada / notificar / suspender / desligar
- [x] Tela da fila de execução (Fluxos → Fila de execução) e progresso na barra de status

### Modo "Escolher depois" e relatório

- [x] Tela para escolher as imagens favoritas de cada item
- [x] Enviar as escolhidas para uma fila só de 3D
- [x] Relatório final: concluídos, falhos com link para o log, tempo total
- [x] Notificação do sistema ao terminar

### Galeria completa

- [x] Filtros por data, modelo, fluxo e tipo (2D/3D)
- [x] Comparar variações lado a lado

### O que o SD 1.5 não cobre

Coisas novas. A pasta de modelos vem primeiro: `~/.local/share/voxel/models` está enchendo o disco da home. O título curto usa um GGUF leve se existir, senão o Ollama; a imagem não espera. As famílias além do SD 1.5 seguem o hardware: FP16 e INT8 entram, FP8 fica com ressalva, e a falta de VRAM não impede o usuário de tentar.

- [x] Escolher a pasta de modelos. O padrão continua o de hoje. A troca pergunta se move os arquivos já baixados. Download e importação usam a pasta escolhida
- [x] Título curto no prompt recente, lido por um modelo de texto antes da imagem. Medir primeiro um modelo leve em GGUF nesta máquina. Ollama fica para o caso de essa medição não achar caminho. A imagem não espera um título que falhou
- [x] Medir na RX 7600 o que o stable-diffusion.cpp já abre além do SD 1.5: SDXL, Flux quantizado e Qwen Image em INT8, FP16 ou GGUF, dentro dos 8 GB. Ligar as famílias que completam uma imagem. As que não cabem ficam no seletor com o motivo

---

## Fase 5 — Polimento da 1.0

- [x] Tela de diagnóstico com relatório copiável (hardware, ISA, driver, backend, versões, combinações que falharam, últimos erros) (§6.8). Mesma tela de Configurações → Logs; o menu Ajuda abre essa seção
- [x] Botão "Refazer setup de hardware" (Configurações e Ajuda), limpando a memória de compatibilidade e preservando modelos (§6.7)
- [x] Verificação rápida de hardware na inicialização e aviso de mudança (GPU, driver, ROCm)
- [x] Ações "Tentar novamente com configuração segura" no modal de erro ligadas aos fallbacks
- [x] Botão "Pesquisar este erro" no modal: monta a consulta (GPU, ISA, ROCm/HIP, sinal, stderr) e abre o navegador; confirma que não envia prompt nem imagem (`docs/PLANEJAMENTO.md` §8.4, nível 0)
- [x] Checagens locais antes de gerar e no modal de erro: família do arquivo vs preset (Qwen com config de Flux, etc.), partes faltando, sampler e backend (`docs/PLANEJAMENTO.md` §8.5)
- [ ] Revisão completa das traduções pt-BR e en
- [ ] README: dependências por distribuição (Arch/CachyOS, Debian/Ubuntu, Fedora), verificação do Vulkan, compilação e uso
- [ ] Documentação de uso (geração, edição, 3D, fluxos)
- [ ] Checklist de testes manuais na RX 7600 antes de marcar a 1.0
- [ ] Tag e release `v1.0.0` no GitHub

---

## Após a 1.0

- [ ] Rigging automático de personagens (§4.4)
- [ ] API local / CLI para integração com engines e scripts (§4.4)
- [x] Pesquisa de erro no próprio Voxel: buscar na web e listar fontes no modal (§8.4, nível 1)
- [x] Parecer local do erro: o GGUF/Ollama da legenda lê os trechos e sugere causa e ação, só com clique e sem prompt/imagem (§8.4, nível 2)

## Backlog

- [ ] Importação de itens de fluxo via CSV/planilha (§5.7)
- [ ] Wildcards no prompt (§5.7)
- [ ] Presets de estilo no painel (§4.5)
- [x] LoRAs (§4.5)
- [ ] Treinar LoRA: ajuste leve em cima de um modelo que já gera, no PyTorch do ambiente 3D, e gravar o `.safetensors` para o painel usar. Não é o item acima (arquivo pronto). Treinar o modelo-base do zero não cabe nos 8 GB desta placa
- [x] Selo que distingue formato e quantização (safetensors, GGUF, MLX, NVFP4, Q4_K_M e afins), além do tamanho do arquivo (`docs/pesquisa/formatos-de-modelo.md`)
- [x] Upscale de imagens (§4.6): binário `realesrgan-ncnn-vulkan` (MIT), não o Upscayl AGPL
- [x] Presets Foto/Anime e escala 2×/4× no bloco Edição (substituir o stub)
- [x] Escolher uma imagem ou uma pasta; saída PNG ao lado, sem apagar o original
- [x] Modelos NCNN no catálogo (`x4plus`, `animevideov3-x2`, `animevideov3-x4`)
- [ ] Medir 2× e 4× na RX 7600 (tempo, VRAM, pasta com vários PNG)
- [ ] `PKGBUILD` (AUR) ou AppImage nas releases (§12.3)
