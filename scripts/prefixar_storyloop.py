#!/usr/bin/env python3
"""Põe o prefixo "StoryLoop__" nos vídeos baixados de storyloop.com.

    Radiant_Forest_HD.mp4  →  StoryLoop__Radiant_Forest_HD.mp4

Uso:
    python3 prefixar_storyloop.py ~/Downloads/*_HD.mp4

Só renomeia os arquivos passados na linha de comando. Arquivos que já têm o
prefixo ficam como estão, então dá para rodar de novo sem problema.

Não atualiza o curadoria.json: use em vídeos recém-baixados, antes de
abri-los no video-loop-curator.
"""

import sys
from pathlib import Path

PREFIXO = "StoryLoop__"


def main() -> None:
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    erros = 0
    for nome in sys.argv[1:]:
        arq = Path(nome)
        if not arq.is_file():
            print(f"   {nome}: não achei o arquivo")
            erros += 1
            continue
        if arq.name.lower().startswith(PREFIXO.lower()):
            print(f"   {arq.name}: já tem o prefixo")
            continue
        novo = arq.with_name(PREFIXO + arq.name)
        if novo.exists():
            print(f"   {arq.name}: já existe um {novo.name}")
            erros += 1
            continue
        arq.rename(novo)
        print(f"   {arq.name}  →  {novo.name}")
    sys.exit(1 if erros else 0)


if __name__ == "__main__":
    main()
