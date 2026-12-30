"""Ambiente comum dos scripts de gente: bpy como módulo + MPFB como extensão, tudo dentro de dados-gente/.

Todo script do pipeline começa com:

    import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import ambiente; bpy = ambiente.iniciar()

(os scripts rodam com `python -I`, que não põe a pasta do script no sys.path; por isso a linha acima).

O Blender guarda configuração e extensões em ~/.config/blender; aqui isso é desviado para
dados-gente/blender-user (variável BLENDER_USER_RESOURCES), para não sujar a máquina.
"""
import os
import shutil
import sys
import zipfile

RAIZ = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
DADOS = os.path.join(RAIZ, "dados-gente")
BAIXADOS = os.path.join(DADOS, "baixados")
PACOTES = os.path.join(BAIXADOS, "pacotes")
USUARIO_BLENDER = os.path.join(DADOS, "blender-user")
MPFB_ZIP = os.path.join(BAIXADOS, "mpfb", "add-on-mpfb-v2.0.18.zip")
SAIDA = os.path.join(RAIZ, "assets", "gente")
FOTOS = os.path.join(RAIZ, "fotos", "gente")
TRABALHO = os.path.join(DADOS, "trabalho")

MODULO_MPFB = "bl_ext.user_default.mpfb"


def _instalar_mpfb():
    """Descompacta a extensão MPFB no repositório user_default (uma vez)."""
    destino = os.path.join(USUARIO_BLENDER, "extensions", "user_default", "mpfb")
    if not os.path.isfile(os.path.join(destino, "blender_manifest.toml")):
        os.makedirs(destino, exist_ok=True)
        with zipfile.ZipFile(MPFB_ZIP) as z:
            z.extractall(destino)
    return destino


def pasta_dados_mpfb():
    """Pasta de dados de usuário do MPFB (onde ele procura skins, clothes, hair...)."""
    return os.path.join(USUARIO_BLENDER, "extensions", ".user", "user_default", "mpfb", "data")


def _instalar_pacotes():
    """Funde cada pacote baixado (dados-gente/baixados/pacotes/<nome>/) na pasta de dados do MPFB.

    É o que o botão "load pack from zip" do MPFB faz. Só copia arquivos; nada é executado.
    Um arquivo .instalado por pacote evita recopiar.
    """
    dados = pasta_dados_mpfb()
    os.makedirs(dados, exist_ok=True)
    if not os.path.isdir(PACOTES):
        return
    for nome in sorted(os.listdir(PACOTES)):
        origem = os.path.join(PACOTES, nome)
        if not os.path.isdir(origem) or nome.endswith(".tmp"):
            continue
        marca = os.path.join(dados, ".instalado_" + nome)
        if os.path.exists(marca):
            continue
        shutil.copytree(origem, dados, dirs_exist_ok=True, symlinks=False)
        open(marca, "w").close()


def iniciar(silencioso=True):
    """Prepara o ambiente e devolve o módulo bpy com o MPFB habilitado."""
    os.environ["BLENDER_USER_RESOURCES"] = USUARIO_BLENDER
    for p in (USUARIO_BLENDER, TRABALHO):
        os.makedirs(p, exist_ok=True)
    _instalar_mpfb()
    _instalar_pacotes()
    import bpy  # noqa: só depois de fixar BLENDER_USER_RESOURCES
    import addon_utils
    prefs = bpy.context.preferences
    # Sem acesso à rede a partir do Blender (o MPFB só usa rede para falar com o MakeHuman local).
    prefs.system.use_online_access = False
    if MODULO_MPFB not in prefs.addons:
        bpy.ops.preferences.addon_enable(module=MODULO_MPFB)
    if MODULO_MPFB not in prefs.addons:
        raise RuntimeError("não consegui habilitar o MPFB")
    return bpy


def mpfb():
    """Módulo raiz do MPFB (para importar serviços: ambiente.servicos())."""
    import importlib
    return importlib.import_module(MODULO_MPFB)


def servico(nome_modulo, nome_classe):
    """Ex.: servico('humanservice', 'HumanService')."""
    import importlib
    m = importlib.import_module(MODULO_MPFB + ".services." + nome_modulo)
    return getattr(m, nome_classe)


def cena_vazia():
    """Zera a cena sem recarregar preferências (mantém o MPFB habilitado)."""
    import bpy
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    for bloco in (bpy.data.meshes, bpy.data.armatures, bpy.data.materials, bpy.data.images,
                  bpy.data.cameras, bpy.data.lights, bpy.data.node_groups, bpy.data.actions,
                  bpy.data.curves, bpy.data.textures):
        for d in list(bloco):
            if d.users == 0 or True:
                try:
                    bloco.remove(d)
                except Exception:
                    pass
