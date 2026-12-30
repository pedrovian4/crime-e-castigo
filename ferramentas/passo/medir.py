"""Mede o passo de `src/povo/esqueleto.rs` fora do jogo: joelho, coxa e altura da bacia ao longo
do ciclo, contra os valores de uma pessoa andando (plano 12).

Uso: python ferramentas/passo/medir.py [velocidade] [--antigo]
As fórmulas daqui são cópia das de `pisada` e `postura`; mudou lá, muda aqui.
"""
import math, sys

PI, TAU = math.pi, math.tau

def amaciar(t):
    t = min(max(t, 0.0), 1.0)
    return t * t * (3 - 2 * t)

def suave(a, b, x):
    return amaciar((x - a) / (b - a))

def mistura(a, b, t):
    return a + (b - a) * t

def minimo_suave(vs, k):
    m = min(vs)
    return m - math.log(sum(math.exp(-k * (v - m)) for v in vs)) / k

def quase_o_menor(vs, k):
    """Média que pesa quase tudo no menor: sem bico, e igual ao menor quando todos empatam."""
    m = min(vs)
    ps = [math.exp(-k * (v - m)) for v in vs]
    return sum(p * v for p, v in zip(ps, vs)) / sum(ps)

class Antigo:
    CHEGADA, ADIANTE, SOBE, TETO, K, ALCANCE = 0.22, 0.42, 0.66, 0.039, 70.0, 0.99
    def pisada(s, u, passada, apoio, erguer, impulso, pe):
        frente = passada * apoio * s.ADIANTE
        if u < apoio:
            chega = 1 - suave(0, 0.14, u / apoio)
            gira = impulso * suave(s.SOBE, 1.0, u / apoio)
            return frente - u * passada + pe * (1 - math.cos(gira)), pe * math.sin(gira), gira - s.CHEGADA * chega
        t = (u - apoio) / (1 - apoio)
        saida = frente - apoio * passada + pe * (1 - math.cos(impulso))
        m = -passada * (1 - apoio)
        t2, t3 = t * t, t ** 3
        z = (2 * t3 - 3 * t2 + 1) * saida + (t3 - 2 * t2 + t) * m + (-2 * t3 + 3 * t2) * frente + (t3 - t2) * m
        alto = pe * math.sin(impulso) * (1 - suave(0, 0.5, t)) + erguer * math.sin(PI * t) ** 2
        return z, alto, mistura(impulso, -s.CHEGADA, suave(0, 0.7, t))
    def teto(s, u, perna, anda, rapidez):
        return -0.004 - s.TETO * perna * anda

def hermite(p0, v0, p1, v1, s):
    s2, s3 = s * s, s ** 3
    return (2 * s3 - 3 * s2 + 1) * p0 + (s3 - 2 * s2 + s) * v0 + (-2 * s3 + 3 * s2) * p1 + (s3 - s2) * v1

class Novo(Antigo):
    """O pé rola de verdade: sobre o calcanhar ao chegar, sobre a junta dos dedos quando o
    calcanhar sobe e, no fim, sobre a ponta dos dedos. A bacia anda em onda, perto da perna reta."""
    CHEGADA, ADIANTE, SOBE, DOBRA, K, ALCANCE = 0.30, 0.37, 0.60, 0.8, 150.0, 0.996
    TOPO, OSCILA, FIXO = 0.006, (0.014, 0.03), 0.003
    ERGUER, IMPULSO = 0.03, 1.3
    ALTO, DEDOS, TRAS = 0.06, 0.45, 0.35  # tornozelo acima da junta; dedos e calcanhar em frações do pé
    def chegada(s, a, pe):
        tras, baixo = s.TRAS * pe, s.ALTO + 0.02
        return -tras * (1 - math.cos(a)) - baixo * math.sin(a), tras * math.sin(a) - baixo * (1 - math.cos(a))
    def dedos_em(s, g):
        x = max(g - s.DOBRA, 0.0)
        return x * x / (x + 0.15)
    def rolar(s, g, pe):
        """Quanto o tornozelo avança e sobe com o pé inclinado `g` de bico para baixo."""
        t = s.dedos_em(g)
        d = s.DEDOS * pe
        return pe * (1 - math.cos(g)) + s.ALTO * math.sin(g) + d * (1 - math.cos(t)), pe * math.sin(g) - s.ALTO * (1 - math.cos(g)) + d * math.sin(t)
    def pisada(s, u, passada, apoio, erguer, impulso, pe):
        frente = passada * apoio * s.ADIANTE
        if u < apoio:
            t = u / apoio
            chega = s.CHEGADA * (1 - suave(0, 0.14, t))
            r = min(max((t - s.SOBE) / (1 - s.SOBE), 0.0), 1.0)
            gira = impulso * r * r
            (az, ay), (bz, by) = s.chegada(chega, pe), s.rolar(gira, pe)
            return frente - u * passada + az + bz, ay + by, gira - chega
        t = (u - apoio) / (1 - apoio)
        dura = 1 - apoio
        gl = impulso * 2 / (apoio * (1 - s.SOBE)) * dura
        z0, y0 = s.rolar(impulso, pe)
        e = 1e-4
        za, ya = s.rolar(impulso - e, pe)
        vz0, vy0 = -passada * dura + (z0 - za) / e * gl, (y0 - ya) / e * gl
        dz, dy = s.chegada(s.CHEGADA, pe)
        z = hermite(frente - apoio * passada + z0, vz0, frente + dz, -passada * dura, t)
        y = (y0 + (vy0 + 3 * y0) * t) * (1 - t) ** 3 + dy * t * t * (3 - 2 * t) + erguer * math.sin(PI * t) ** 2
        return z, y, hermite(impulso, 0.42 * gl, -s.CHEGADA, 0.0, min(t / 0.7, 1.0))
    def teto(s, u, perna, anda, rapidez):
        oscila = perna * min(max(s.OSCILA[0] + s.OSCILA[1] * (rapidez - 0.8), 0.012), 0.07)
        return -s.FIXO - (s.TOPO * perna + oscila * 0.5 * (1 - math.cos(2 * TAU * (u - 0.31)))) * anda
    def folga(s, z, y, inc, pe):
        """Altura do ponto mais baixo do pé em relação ao chão (negativa: furou)."""
        baixo = s.ALTO + 0.02
        ponta = y - (pe * math.sin(inc) + s.ALTO * math.cos(inc)) + s.ALTO - (s.DEDOS * pe) * math.sin(s.dedos_em(inc)) if inc > 0 else y + pe * math.sin(-inc) - baixo * math.cos(inc) + baixo
        calc = y + (s.TRAS * pe) * math.sin(inc) - baixo * math.cos(inc) + baixo
        return min(ponta, calc)

def ciclo(m, rapidez, coxa=0.42, canela=0.40, pe=0.13, n=200):
    perna = coxa + canela
    anda = suave(0.08, 0.5, rapidez)
    corre = suave(2.2, 3.6, rapidez)
    passada = perna * (0.9 + 1.55 * rapidez / math.sqrt(9.81 * perna))
    apoio = mistura(0.63, 0.36, corre)
    largo = min(passada / (1.6 * perna), 1.8)
    linhas = []
    for i in range(n):
        c = i / n
        tetos, pes = [], []
        for s in range(2):
            u = (c + 0.5 * s) % 1.0
            z, y, inc = m.pisada(u, passada, apoio, perna * (getattr(m, 'ERGUER', 0.075) + 0.17 * corre), getattr(m, 'IMPULSO', 0.95), pe)
            # A bacia gira e leva o quadril do pé da frente um pouco adiante.
            zq = (1 if s == 0 else -1) * 0.09 * math.sin(0.085 * largo * anda * math.cos(TAU * c)) if isinstance(m, Novo) else 0.0
            pes.append((z * anda - zq, y * anda, inc, z, y))
            alcance = m.ALCANCE * perna
            tetos.append(y * anda + math.sqrt(max(alcance * alcance - (z * anda - zq) ** 2, 1e-4)) - perna)
        tetos.append(m.teto(c, perna, anda, rapidez))
        desce = quase_o_menor(tetos, m.K) if isinstance(m, Novo) else minimo_suave(tetos, m.K)
        z, y, inc, z0, y0 = pes[0]
        d = math.hypot(z, perna + desce - y)
        falta = max(d - perna * 0.9995, 0.0)
        d = min(d, perna * 0.9995)
        cosj = (coxa * coxa + canela * canela - d * d) / (2 * coxa * canela)
        joelho = 180 - math.degrees(math.acos(max(-1, min(1, cosj))))
        linha = math.atan2(z, perna + desce - y)
        cosq = (coxa * coxa + d * d - canela * canela) / (2 * coxa * d)
        coxa_ang = math.degrees(linha + math.acos(max(-1, min(1, cosq))))
        folga = m.folga(z0, y0, inc, pe) if hasattr(m, 'folga') else 0.0
        linhas.append((c, joelho, coxa_ang, desce, math.degrees(inc), folga, falta))
    return linhas, passada

PESSOA = {0: (24, 5), 5: (23, 11), 10: (22, 17), 20: (15, 16), 30: (6, 9), 40: (-3, 5), 50: (-11, 11), 60: (-8, 35), 65: (0, 50), 70: (8, 60), 80: (21, 50), 90: (26, 20)}

def relato(m, rapidez):
    linhas, passada = ciclo(m, rapidez)
    n = len(linhas)
    print(f"{type(m).__name__} a {rapidez} m/s: passada {passada:.2f} m, {120 * rapidez / passada:.0f} passos/min")
    print("   %   coxa (pessoa)  joelho (pessoa)  bacia cm   pé")
    eq = [0.0, 0.0]
    for p, (cp, jp) in PESSOA.items():
        c, j, cx, d, inc, _, _ = linhas[p * n // 100]
        eq[0] += (cx - cp) ** 2; eq[1] += (j - jp) ** 2
        print(f"  {p:3d}  {cx:6.1f} ({cp:4d})   {j:6.1f} ({jp:3d})     {100 * d:6.2f}   {inc:5.1f}")
    ds = [l[3] for l in linhas]
    tranco = max(abs(ds[i] - ds[i - 1]) for i in range(n)) * n / 200
    vj = max(abs(linhas[i][1] - linhas[i - 1][1]) for i in range(n)) * n * (rapidez / passada)
    vc = max(abs(linhas[i][2] - linhas[i - 1][2]) for i in range(n)) * n * (rapidez / passada)
    print(f"  bacia sobe e desce {100 * (max(ds) - min(ds)):.1f} cm; maior degrau {1000 * tranco:.1f} mm por 1/200 de ciclo")
    print(f"  o pé fura o chão em até {-1000 * min(l[5] for l in linhas):.1f} mm; a perna deixa de alcançar {1000 * max(l[6] for l in linhas):.1f} mm")
    print(f"  erro médio: coxa {math.sqrt(eq[0] / len(PESSOA)):.1f} graus, joelho {math.sqrt(eq[1] / len(PESSOA)):.1f} graus; joelho até {vj:.0f} graus/s, coxa até {vc:.0f} graus/s\n")

if __name__ == "__main__":
    v = float(next((a for a in sys.argv[1:] if not a.startswith("-")), 1.4))
    if "--antigo" in sys.argv:
        relato(Antigo(), v)
    relato(Novo(), v)
