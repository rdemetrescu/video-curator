#!/usr/bin/env python3
"""Renomeia vídeos baixados do Pixabay para o título da página do vídeo.

    6044-188286505_medium.mp4  →  Pixabay__Colorful swirling nebula in deep space-6044.mp4

O prefixo "Pixabay__" mostra de onde o vídeo veio e marca os que já foram
renomeados (o script não mexe neles de novo).

Feito para pastas do video-loop-curator: atualiza também o curadoria.json, o
analise.json e as prévias da galeria (.previas/), para as marcações, as cores
e as prévias continuarem valendo.

Uso:
    PIXABAY_KEY=sua_chave python3 renomear_pixabay.py PASTA
    python3 renomear_pixabay.py PASTA --desfazer

A chave é gratuita: entre na sua conta do Pixabay e abra
https://pixabay.com/api/docs/ (ela aparece na seção "Parameters", em "key").

Como funciona:
- Só entram arquivos cujo nome começa pelo número do vídeo no Pixabay:
  "6044-188286505_medium.mp4", "107183-675298891.mp4", "206846_medium.mp4",
  "219749.mp4". Os outros ficam como estão.
- Para cada um, pergunta à API do Pixabay o título do vídeo (em inglês, como
  no site), a duração e o tamanho de cada qualidade (tiny, small, medium,
  large). Se o tamanho do arquivo é igual ao de uma delas, ou se o código do
  nome ("6044-188286505") é o mesmo dos arquivos do Pixabay, é o mesmo vídeo.
  Se não (só o número no nome, por exemplo), confere a duração pelo
  ffprobe, se estiver instalado: diferente, o número podia ser de outro site.
- Mostra a lista "antigo → novo" e só renomeia depois que você confirmar.
- Grava em PASTA/renomeados-pixabay.json o que foi renomeado; --desfazer usa
  esse arquivo para voltar os nomes antigos.

Feche o video-loop-curator antes: aberto, ele grava o curadoria.json com os nomes
antigos por cima.

Só usa a biblioteca padrão do Python (3.8 ou mais novo).
"""

import json
import os
import re
import shutil
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

API = "https://pixabay.com/api/videos/"
# 100 consultas por minuto no plano gratuito: uma a cada 0,7 s fica abaixo
INTERVALO = 0.7
# Diferença aceita entre a duração do arquivo e a do Pixabay, em segundos
TOLERANCIA = 1.5
EXTENSOES = {".mp4", ".webm", ".mov", ".mkv", ".avi"}
# "6044-188286505_medium.mp4", "107183-675298891.mp4", "206846_medium.mp4"
PADRAO = re.compile(r"^(\d+)(?:-\d+)?(?:_(?:tiny|small|medium|large))?$")
REGISTRO = "renomeados-pixabay.json"
PREFIXO = "Pixabay__"
PREVIAS = ".previas"
# Caracteres que o Windows não aceita em nomes de arquivo
PROIBIDOS = re.compile(r'[<>:"/\\|?*\x00-\x1f]')


def previa(nome: str) -> str:
    """Nome da prévia da galeria, como o video-loop-curator gera."""
    p = Path(nome)
    return f"{p.stem} ({p.suffix.lstrip('.')}) - previa.mp4"


MAX_TAGS = 4  # se o vídeo não tiver título, usa as 4 primeiras tags


def titulo(hit: dict, video_id: int) -> str:
    """Título da página do vídeo (o "heading" da API, sem o " Video" do fim)
    + número: 'Pixabay__Colorful swirling nebula in deep space-6044'."""
    nome = re.sub(r"(\s+video)+$", "", (hit.get("heading") or "").strip(),
                  flags=re.IGNORECASE)
    if not nome:
        tags = []
        for tag in (hit.get("tags") or "").split(","):
            tag = tag.strip().lower()
            if tag and tag not in tags:
                tags.append(tag)
        nome = "-".join(tags[:MAX_TAGS])
    nome = re.sub(r"\s+", " ", PROIBIDOS.sub("", nome)).strip(" .")
    return PREFIXO + (f"{nome}-{video_id}" if nome else str(video_id))


def consultar(chave: str, video_id: int):
    """Tags e duração do vídeo no Pixabay; None se o número não existe lá."""
    url = API + "?" + urllib.parse.urlencode(
        {"key": chave, "id": video_id}
    )
    for tentativa in range(3):
        try:
            pedido = urllib.request.Request(url, headers={"User-Agent": "renomear-pixabay/1.0"})
            with urllib.request.urlopen(pedido, timeout=30) as r:
                dados = json.load(r)
            hits = dados.get("hits") or []
            return hits[0] if hits else None
        except urllib.error.HTTPError as e:
            corpo = e.read().decode("utf-8", "replace")
            if e.code in (400, 401, 403) and "key" in corpo.lower():
                sys.exit(f"\nA chave do Pixabay foi recusada: {corpo.strip()}")
            if e.code == 400 and "id" in corpo.lower():
                return None  # número fora da faixa: não existe no Pixabay
            if e.code >= 500 and tentativa < 2:  # falha passageira do Pixabay
                time.sleep(5)
                continue
            if e.code == 429:  # passou do limite: espera e tenta de novo
                time.sleep(30)
                continue
            if e.code == 403:
                sys.exit(
                    f"\nO Pixabay bloqueou o acesso (HTTP 403: {corpo.strip()}).\n"
                    "Espere alguns minutos e tente de novo."
                )
            raise RuntimeError(f"HTTP {e.code}: {corpo.strip()}") from e
        except urllib.error.URLError as e:
            if tentativa == 2:
                raise RuntimeError(f"sem conexão com o Pixabay: {e.reason}") from e
            time.sleep(5)
    raise RuntimeError("o Pixabay não respondeu")


def duracao(arquivo: Path):
    """Duração em segundos pelo ffprobe; None se não der para saber."""
    try:
        r = subprocess.run(
            [
                "ffprobe", "-v", "error",
                "-show_entries", "format=duration",
                "-of", "default=nw=1:nk=1",
                str(arquivo),
            ],
            capture_output=True, text=True, timeout=60,
        )
        return float(r.stdout.strip())
    except (OSError, ValueError, subprocess.SubprocessError):
        return None


def ler_json(caminho: Path):
    if not caminho.exists():
        return None
    with open(caminho, encoding="utf-8") as f:
        return json.load(f)


def gravar_json(caminho: Path, dados) -> None:
    """Grava num temporário e troca, para não deixar o arquivo pela metade."""
    tmp = caminho.with_name(caminho.name + ".tmp")
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(dados, f, ensure_ascii=False, indent=2)
        f.write("\n")
    os.replace(tmp, caminho)


def trocar_chaves(pasta: Path, nomes: dict) -> None:
    """Troca os nomes dos vídeos no curadoria.json e no analise.json."""
    for arquivo in ("curadoria.json", "analise.json"):
        caminho = pasta / arquivo
        dados = ler_json(caminho)
        if not dados or not isinstance(dados.get("videos"), dict):
            continue
        # Cópia do estado de antes da primeira renomeação (não sobrescreve)
        copia = caminho.with_name(caminho.name + ".antes-de-renomear")
        if not copia.exists():
            shutil.copy2(caminho, copia)
        dados["videos"] = {nomes.get(k, k): v for k, v in dados["videos"].items()}
        gravar_json(caminho, dados)


def renomear(pasta: Path, nomes: dict) -> dict:
    """Renomeia os vídeos e as prévias; devolve o que deu certo."""
    feitos = {}
    for antigo, novo in nomes.items():
        try:
            (pasta / antigo).rename(pasta / novo)
        except OSError as e:
            print(f"   ✗ {antigo}: {e}")
            continue
        feitos[antigo] = novo
        p_antiga = pasta / PREVIAS / previa(antigo)
        if p_antiga.exists():
            try:
                p_antiga.rename(pasta / PREVIAS / previa(novo))
            except OSError:
                pass  # o video-loop-curator gera a prévia de novo
    trocar_chaves(pasta, feitos)
    return feitos


def confirmar(pergunta: str) -> bool:
    try:
        return input(f"{pergunta} [s/N] ").strip().lower() in ("s", "sim")
    except EOFError:
        return False


def desfazer(pasta: Path) -> None:
    registro = pasta / REGISTRO
    feitos = ler_json(registro)
    if not feitos:
        sys.exit(f"Não achei {registro}: nada para desfazer.")
    volta = {novo: antigo for antigo, novo in feitos.items()
             if (pasta / novo).exists() and not (pasta / antigo).exists()}
    if not volta:
        sys.exit("Nenhum dos vídeos do registro está com o nome novo.")
    for novo, antigo in volta.items():
        print(f"   {novo}  →  {antigo}")
    if not confirmar(f"\nVoltar {len(volta)} vídeo(s) ao nome antigo?"):
        sys.exit("Nada foi alterado.")
    feitos_agora = renomear(pasta, volta)
    restantes = {a: n for a, n in feitos.items() if n not in feitos_agora}
    if restantes:
        gravar_json(registro, restantes)
    else:
        registro.unlink()
    print(f"\n✓ {len(feitos_agora)} vídeo(s) voltaram ao nome antigo.")


def main() -> None:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if len(args) != 1 or not Path(args[0]).is_dir():
        sys.exit(__doc__)
    pasta = Path(args[0]).resolve()
    if "--desfazer" in sys.argv:
        desfazer(pasta)
        return

    chave = os.environ.get("PIXABAY_KEY", "").strip()
    if not chave:
        sys.exit("Falta a chave do Pixabay: rode com PIXABAY_KEY=sua_chave "
                 "(ela está em https://pixabay.com/api/docs/).")
    tem_ffprobe = shutil.which("ffprobe") is not None
    if not tem_ffprobe:
        print("⚠ ffprobe não encontrado: a duração não será conferida.\n")

    candidatos = []
    for arq in sorted(pasta.iterdir()):
        if arq.is_file() and arq.suffix.lower() in EXTENSOES:
            m = PADRAO.match(arq.stem)
            if m:
                candidatos.append((arq, int(m.group(1))))
    if not candidatos:
        sys.exit("Nenhum vídeo com nome do Pixabay nesta pasta.")

    print(f"Consultando {len(candidatos)} vídeo(s) no Pixabay…")
    nomes, pulados, usados, conferidos = {}, [], set(), {}
    for i, (arq, video_id) in enumerate(candidatos, 1):
        print(f"\r   {i}/{len(candidatos)}", end="", flush=True)
        try:
            hit = consultar(chave, video_id)
        except RuntimeError as e:
            pulados.append((arq.name, str(e)))
            continue
        finally:
            time.sleep(INTERVALO)
        if not hit:
            pulados.append((arq.name, f"o número {video_id} não existe no Pixabay"))
            continue
        tamanho = arq.stat().st_size
        qualidade = next((q for q, v in (hit.get("videos") or {}).items()
                          if v.get("size") == tamanho), None)
        codigo = re.match(r"\d+-\d+", arq.stem)  # "6044-188286505"
        do_pixabay = codigo and any(
            v.get("url", "").rsplit("/", 1)[-1].startswith(codigo.group(0) + "_")
            for v in (hit.get("videos") or {}).values())
        if qualidade:
            conferido = f"tamanho igual ao {qualidade}"
        elif do_pixabay:
            qualidade = conferido = "código do arquivo confere"
        else:
            conferido = "só a duração confere" if tem_ffprobe else "nada conferido"
        if not qualidade and tem_ffprobe and hit.get("duration"):
            local = duracao(arq)
            if local is not None and abs(local - hit["duration"]) > TOLERANCIA:
                pulados.append((arq.name, f"duração {local:.0f} s, no Pixabay "
                                f"{hit['duration']} s: deve ser outro vídeo"))
                continue
        novo = titulo(hit, video_id) + arq.suffix.lower()
        if novo == arq.name:
            continue
        if (pasta / novo).exists() or novo in usados:
            pulados.append((arq.name, f"já existe um {novo}"))
            continue
        usados.add(novo)
        nomes[arq.name] = novo
        conferidos[arq.name] = conferido
    print("\n")

    for antigo, novo in nomes.items():
        print(f"   {antigo}  →  {novo}   ({conferidos[antigo]})")
    if pulados:
        print("\nFicam com o nome atual:")
        for nome, motivo in pulados:
            print(f"   {nome}: {motivo}")
    if not nomes:
        sys.exit("\nNada para renomear.")

    print("\nFeche o video-loop-curator antes de continuar.")
    if not confirmar(f"Renomear {len(nomes)} vídeo(s)?"):
        sys.exit("Nada foi alterado.")
    feitos = renomear(pasta, nomes)
    registro = pasta / REGISTRO
    anteriores = ler_json(registro) or {}
    gravar_json(registro, {**anteriores, **feitos})
    print(f"\n✓ {len(feitos)} vídeo(s) renomeado(s). Para desfazer: "
          f"python3 {Path(sys.argv[0]).name} \"{pasta}\" --desfazer")


if __name__ == "__main__":
    main()
