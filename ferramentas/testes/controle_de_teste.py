#!/usr/bin/env python3
"""Controle de mentira, para conferir o jogo no joystick sem ninguém na cadeira.

Cria um controle virtual (com cara de Xbox 360) pelo /dev/uinput e aperta o que o roteiro
manda, cada coisa no seu instante. O controle some quando o programa termina.

    ferramentas/testes/controle_de_teste.py 12 '3:ly=1' '7:ly=0' '8:a' '9:rx=0.6' '10:rx=0'

O primeiro número é quantos segundos o controle fica ligado. Cada passo é `instante:ação`:
um botão (a b x y lb rb select start l3 r3 cima baixo esquerda direita) é apertado e solto;
`ly=1` empurra o analógico esquerdo para a frente, `rx=0.6` vira o direito, `rt=1` puxa o
gatilho. Os eixos ficam onde foram postos até outro passo mexer neles.
"""
import fcntl
import os
import struct
import sys
import time

EV_SYN, EV_KEY, EV_ABS = 0, 1, 3
BOTOES = {"a": 0x130, "b": 0x131, "y": 0x133, "x": 0x134, "lb": 0x136, "rb": 0x137, "select": 0x13A, "start": 0x13B, "l3": 0x13D, "r3": 0x13E}
EIXOS = {"lx": 0, "ly": 1, "lt": 2, "rx": 3, "ry": 4, "rt": 5, "hx": 16, "hy": 17}
DIRECIONAL = {"cima": ("hy", -1), "baixo": ("hy", 1), "esquerda": ("hx", -1), "direita": ("hx", 1)}
UI_SET_EVBIT, UI_SET_KEYBIT, UI_SET_ABSBIT, UI_DEV_CREATE, UI_DEV_DESTROY = 0x40045564, 0x40045565, 0x40045567, 0x5501, 0x5502


def limites(eixo):
    if eixo in ("lt", "rt"):
        return 0, 255
    if eixo in ("hx", "hy"):
        return -1, 1
    return -32768, 32767


def criar():
    fd = os.open("/dev/uinput", os.O_WRONLY | os.O_NONBLOCK)
    fcntl.ioctl(fd, UI_SET_EVBIT, EV_KEY)
    fcntl.ioctl(fd, UI_SET_EVBIT, EV_ABS)
    for codigo in BOTOES.values():
        fcntl.ioctl(fd, UI_SET_KEYBIT, codigo)
    minimos, maximos = [0] * 64, [0] * 64
    for nome, codigo in EIXOS.items():
        fcntl.ioctl(fd, UI_SET_ABSBIT, codigo)
        minimos[codigo], maximos[codigo] = limites(nome)
    nome = b"Microsoft X-Box 360 pad"
    # uinput_user_dev: nome, barramento USB, fabricante, produto, versão, efeitos, e os limites dos eixos.
    ficha = struct.pack("80sHHHHI", nome, 3, 0x045E, 0x028E, 0x0114, 0)
    ficha += struct.pack("64i", *maximos) + struct.pack("64i", *minimos) + struct.pack("64i", *([0] * 64)) + struct.pack("64i", *([0] * 64))
    os.write(fd, ficha)
    fcntl.ioctl(fd, UI_DEV_CREATE)
    return fd


def evento(fd, tipo, codigo, valor):
    agora = time.time()
    os.write(fd, struct.pack("llHHi", int(agora), int(agora % 1 * 1e6), tipo, codigo, valor))


def eixo(fd, nome, fracao):
    minimo, maximo = limites(nome)
    valor = fracao * maximo if fracao >= 0 else -fracao * minimo
    # Analógico para a frente é y negativo no aparelho.
    if nome in ("ly", "ry"):
        valor = -valor
    evento(fd, EV_ABS, EIXOS[nome], int(max(minimo, min(maximo, valor))))
    evento(fd, EV_SYN, 0, 0)


def apertar(fd, nome):
    if nome in DIRECIONAL:
        qual, sentido = DIRECIONAL[nome]
        evento(fd, EV_ABS, EIXOS[qual], sentido)
        evento(fd, EV_SYN, 0, 0)
        time.sleep(0.12)
        evento(fd, EV_ABS, EIXOS[qual], 0)
    else:
        evento(fd, EV_KEY, BOTOES[nome], 1)
        evento(fd, EV_SYN, 0, 0)
        time.sleep(0.12)
        evento(fd, EV_KEY, BOTOES[nome], 0)
    evento(fd, EV_SYN, 0, 0)


def main():
    duracao = float(sys.argv[1])
    passos = sorted((float(p.split(":", 1)[0]), p.split(":", 1)[1]) for p in sys.argv[2:])
    fd = criar()
    comeco = time.time()
    try:
        for instante, acao in passos:
            time.sleep(max(0.0, comeco + instante - time.time()))
            if "=" in acao:
                nome, valor = acao.split("=")
                eixo(fd, nome, float(valor))
            else:
                apertar(fd, acao)
            print(f"controle: {instante:.1f} s {acao}", flush=True)
        time.sleep(max(0.0, comeco + duracao - time.time()))
    finally:
        fcntl.ioctl(fd, UI_DEV_DESTROY)
        os.close(fd)


if __name__ == "__main__":
    main()
