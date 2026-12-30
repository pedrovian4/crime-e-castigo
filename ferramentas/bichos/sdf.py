"""Escultura por superfícies implícitas, só com NumPy.

Uma forma é uma lista ordenada de operações: somar uma primitiva (união suave) ou cavar uma
(subtração suave). O campo resultante é negativo dentro do corpo. Coordenadas no sistema do glTF:
x para a esquerda do animal, y para cima, z para a frente; metros.

O modelo é simétrico em x. Primitivas "pares" existem dos dois lados; as "ímpares" ficam só do
lado indicado (não são usadas no corpo, só em detalhes).

Daqui saem:
  - Forma.grade(h): o campo numa grade regular (metade x > 0, espelhada);
  - redes(F, origem, h): malha de quadriláteros pela técnica "surface nets";
  - Forma.em(x, y, z): o campo em pontos soltos (para projetar pontos na superfície e pintar).
"""
import math

import numpy as np

LONGE_VAL = 0.3


def smin(a, b, k):
    if k <= 0:
        return np.minimum(a, b)
    h = np.maximum(k - np.abs(a - b), 0.0) / k
    return np.minimum(a, b) - h * h * (k * 0.25)


def smax(a, b, k):
    return -smin(-a, -b, k)


def rot_xyz(rx=0.0, ry=0.0, rz=0.0):
    """Matriz de rotação (graus): gira em x, depois y, depois z."""
    rx, ry, rz = (math.radians(v) for v in (rx, ry, rz))
    cx, sx, cy, sy, cz, sz = math.cos(rx), math.sin(rx), math.cos(ry), math.sin(ry), math.cos(rz), math.sin(rz)
    mx = np.array([[1, 0, 0], [0, cx, -sx], [0, sx, cx]])
    my = np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]])
    mz = np.array([[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]])
    return mz @ my @ mx


class Cone:
    """Cápsula com raios diferentes nas pontas (round cone). sx achata no eixo x."""

    def __init__(self, a, b, r1, r2, sx=1.0):
        self.a = np.asarray(a, float)
        self.b = np.asarray(b, float)
        self.r1, self.r2, self.sx = float(r1), float(r2), float(sx)
        # um raio não pode engolir o outro
        d = np.linalg.norm(self.b - self.a)
        if d <= abs(r1 - r2) + 1e-6:
            raise ValueError("cone degenerado: %s %s %s %s" % (a, b, r1, r2))
        self.cx = 0.5 * (self.a[0] + self.b[0])
        rm = max(r1, r2)
        self.lo = np.minimum(self.a, self.b) - rm
        self.hi = np.maximum(self.a, self.b) + rm

    def d(self, x, y, z):
        a, b, r1, r2 = self.a, self.b, self.r1, self.r2
        if self.sx != 1.0:
            x = self.cx + (x - self.cx) / self.sx
        ba = b - a
        l2 = float(ba @ ba)
        rr = r1 - r2
        a2 = l2 - rr * rr
        il2 = 1.0 / l2
        pax, pay, paz = x - a[0], y - a[1], z - a[2]
        yy = pax * ba[0] + pay * ba[1] + paz * ba[2]
        zz = yy - l2
        x2 = (pax * l2 - ba[0] * yy) ** 2 + (pay * l2 - ba[1] * yy) ** 2 + (paz * l2 - ba[2] * yy) ** 2
        y2 = yy * yy * l2
        z2 = zz * zz * l2
        k = math.copysign(1.0, rr) * rr * rr * x2 if rr != 0 else 0.0 * x2
        d = (np.sqrt(x2 * a2 * il2) + yy * rr) * il2 - r1
        d = np.where(np.sign(yy) * a2 * y2 < k, np.sqrt(x2 + y2) * il2 - r1, d)
        d = np.where(np.sign(zz) * a2 * z2 > k, np.sqrt(x2 + z2) * il2 - r2, d)
        return d * min(1.0, self.sx)


class Elip:
    """Elipsoide com rotação (graus, ordem x, y, z). n > 2 deixa mais quadrado (superelipsoide)."""

    def __init__(self, c, r, rot=(0, 0, 0), n=2.0):
        self.c = np.asarray(c, float)
        self.r = np.asarray(r, float)
        self.R = rot_xyz(*rot)
        self.n = float(n)
        ext = np.abs(self.R) @ self.r
        self.lo = self.c - ext
        self.hi = self.c + ext

    def d(self, x, y, z):
        c, R, r = self.c, self.R, self.r
        px, py, pz = x - c[0], y - c[1], z - c[2]
        # coordenadas locais = R^T p
        lx = R[0, 0] * px + R[1, 0] * py + R[2, 0] * pz
        ly = R[0, 1] * px + R[1, 1] * py + R[2, 1] * pz
        lz = R[0, 2] * px + R[1, 2] * py + R[2, 2] * pz
        if self.n == 2.0:
            k0 = np.sqrt((lx / r[0]) ** 2 + (ly / r[1]) ** 2 + (lz / r[2]) ** 2)
            k1 = np.sqrt((lx / r[0] ** 2) ** 2 + (ly / r[1] ** 2) ** 2 + (lz / r[2] ** 2) ** 2)
            return np.where(k1 > 1e-9, k0 * (k0 - 1.0) / np.maximum(k1, 1e-9), -float(r.min()))
        n = self.n
        ax, ay, az = np.abs(lx) / r[0], np.abs(ly) / r[1], np.abs(lz) / r[2]
        rho = (ax ** n + ay ** n + az ** n) ** (1.0 / n)
        g = np.sqrt((ax ** (n - 1) / r[0]) ** 2 + (ay ** (n - 1) / r[1]) ** 2 + (az ** (n - 1) / r[2]) ** 2)
        g = g * np.maximum(rho, 1e-6) ** (1 - n)
        return (rho - 1.0) / np.maximum(g, 1.0 / float(r.max()))


class Abaixo:
    """Meio-espaço y < y0 (para cortar o que passa do chão)."""

    def __init__(self, y0=0.0):
        self.y0 = y0
        self.lo = np.array([-9.0, -9.0, -9.0])
        self.hi = np.array([9.0, y0, 9.0])

    def d(self, x, y, z):
        return (y - self.y0) + 0.0 * (x + z)


def _spline(ts, vs, t):
    """Interpolação cúbica monótona (PCHIP simplificada) de vs(ts) nos pontos t."""
    ts = np.asarray(ts, float)
    vs = np.asarray(vs, float)
    h = np.diff(ts)
    delta = np.diff(vs) / h
    m = np.zeros_like(vs)
    m[1:-1] = np.where(delta[:-1] * delta[1:] > 0, 2 * delta[:-1] * delta[1:] / (delta[:-1] + delta[1:] + 1e-30), 0.0)
    m[0], m[-1] = delta[0], delta[-1]
    i = np.clip(np.searchsorted(ts, t) - 1, 0, len(ts) - 2)
    u = np.clip((t - ts[i]) / h[i], 0.0, 1.0)
    h00 = (1 + 2 * u) * (1 - u) ** 2
    h10 = u * (1 - u) ** 2
    h01 = u * u * (3 - 2 * u)
    h11 = u * u * (u - 1)
    return h00 * vs[i] + h10 * h[i] * m[i] + h01 * vs[i + 1] + h11 * h[i] * m[i + 1]


class Loft:
    """Tubo de seção variável ao longo de um eixo reto no plano sagital (x = 0).

    a, b: pontas do eixo como (y, z). Estações: lista de dicts com
      t   posição ao longo do eixo (0 em a, 1 em b)
      c   deslocamento do centro da seção na normal do eixo (m)
      u   meia-altura para o lado "de cima" (normal positiva), d para o lado de baixo
      w   meia-largura em x
      nu, nd  expoentes da superelipse em cima e embaixo (2 = elipse; <2 afina; >2 enquadra)
    A normal positiva é o eixo girado +90 graus de z para y (para um eixo que vai para a frente, é "para cima").
    """
    N = 96

    def __init__(self, a, b, est):
        self.a = np.asarray(a, float)   # (y, z)
        self.b = np.asarray(b, float)
        e = self.b - self.a
        self.L = float(np.linalg.norm(e))
        self.t_y, self.t_z = e[0] / self.L, e[1] / self.L      # tangente (y, z)
        self.n_y, self.n_z = self.t_z, -self.t_y               # normal: +90 graus de z para y
        ts = [s["t"] for s in est]
        tt = np.linspace(ts[0], ts[-1], self.N)
        self.t0, self.t1 = ts[0], ts[-1]
        self.tab = {}
        for ch, padrao in (("c", 0.0), ("u", None), ("d", None), ("w", None), ("nu", 2.0), ("nd", 2.0)):
            vs = [s.get(ch, padrao) for s in est]
            self.tab[ch] = _spline(ts, vs, tt).astype(np.float32)
        rmax = float(max(np.max(self.tab["u"] + np.abs(self.tab["c"])), np.max(self.tab["d"] + np.abs(self.tab["c"]))))
        wmax = float(np.max(self.tab["w"]))
        p0 = self.a + e * self.t0
        p1 = self.a + e * self.t1
        ymin, ymax = min(p0[0], p1[0]) - rmax, max(p0[0], p1[0]) + rmax
        zmin, zmax = min(p0[1], p1[1]) - rmax, max(p0[1], p1[1]) + rmax
        self.lo = np.array([-wmax, ymin, zmin])
        self.hi = np.array([wmax, ymax, zmax])

    def _tab(self, ch, t):
        f = (t - self.t0) / (self.t1 - self.t0) * (self.N - 1)
        f = np.clip(f, 0, self.N - 1.001)
        i = f.astype(np.int32)
        u = (f - i).astype(np.float32)
        tb = self.tab[ch]
        return tb[i] * (1 - u) + tb[i + 1] * u

    def d(self, x, y, z):
        py, pz = y - self.a[0], z - self.a[1]
        s = (py * self.t_y + pz * self.t_z) / self.L            # ao longo do eixo
        v = py * self.n_y + pz * self.n_z                       # na normal
        s, v = np.broadcast_arrays(s, v)
        tc = np.clip(s, self.t0, self.t1)
        v = v - self._tab("c", tc)
        cima = v >= 0
        h = np.where(cima, self._tab("u", tc), self._tab("d", tc))
        n = np.where(cima, self._tab("nu", tc), self._tab("nd", tc))
        w = self._tab("w", tc)
        ax = np.abs(x) / w
        av = np.abs(v) / h
        rho = (ax ** n + av ** n) ** (1.0 / n)
        g = np.sqrt((ax ** (n - 1) / w) ** 2 + (av ** (n - 1) / h) ** 2) * np.maximum(rho, 1e-6) ** (1 - n)
        f = (rho - 1.0) / np.maximum(g, 1.0 / np.maximum(w, h))
        # tampas: além das pontas, distância ao plano da ponta
        fora = np.maximum(self.t0 - s, s - self.t1) * self.L
        return np.where(fora > 0, np.sqrt(np.maximum(f, 0.0) ** 2 + np.maximum(fora, 0.0) ** 2), f)


class Forma:
    def __init__(self):
        self.ops = []      # (sinal, primitiva, k, par, grupo)

    def mais(self, prim, k=0.03, par=True, grupo=""):
        self.ops.append((+1, prim, float(k), par, grupo))
        return prim

    def menos(self, prim, k=0.01, par=True, grupo=""):
        self.ops.append((-1, prim, float(k), par, grupo))
        return prim

    # --- avaliação ---
    def _aplica(self, F, x, y, z, op, xmin_bloco):
        sinal, prim, k, par, _g = op
        d = prim.d(x, y, z)
        if par and prim.lo[0] - k - 0.02 < 0 and not isinstance(prim, Loft):
            d = smin(d, prim.d(-x, y, z), k)
        if sinal > 0:
            return smin(F, d, k)
        return smax(F, -d, k)

    def grade(self, h, lo, hi, grupos=None, relato=False):
        """Campo na metade x > 0. Nós em x = h/2, 3h/2, ...; devolve (F, origem)."""
        lo = np.asarray(lo, float)
        hi = np.asarray(hi, float)
        nx = int(math.ceil(hi[0] / h))
        ny = int(math.ceil((hi[1] - lo[1]) / h)) + 1
        nz = int(math.ceil((hi[2] - lo[2]) / h)) + 1
        xs = (np.arange(nx) + 0.5) * h
        ys = lo[1] + np.arange(ny) * h
        zs = lo[2] + np.arange(nz) * h
        F = np.full((nx, ny, nz), LONGE_VAL, np.float32)
        for op in self.ops:
            sinal, prim, k, par, g = op
            if grupos is not None and g not in grupos:
                continue
            m = k + 2 * h + 0.01
            # um par atravessa o plano: do lado positivo vale a caixa espelhada também
            i0, i1 = np.searchsorted(xs, prim.lo[0] - m), np.searchsorted(xs, prim.hi[0] + m)
            j0, j1 = np.searchsorted(ys, prim.lo[1] - m), np.searchsorted(ys, prim.hi[1] + m)
            k0, k1 = np.searchsorted(zs, prim.lo[2] - m), np.searchsorted(zs, prim.hi[2] + m)
            if i1 <= i0 or j1 <= j0 or k1 <= k0:
                continue
            X = xs[i0:i1, None, None].astype(np.float32)
            Y = ys[None, j0:j1, None].astype(np.float32)
            Z = zs[None, None, k0:k1].astype(np.float32)
            bloco = F[i0:i1, j0:j1, k0:k1]
            F[i0:i1, j0:j1, k0:k1] = self._aplica(bloco, X, Y, Z, op, 0).astype(np.float32)
        origem = np.array([xs[0], ys[0], zs[0]])
        return F, origem

    def em(self, x, y, z, grupos=None):
        """Campo em pontos soltos (vetores 1D). Usa |x|: o corpo é simétrico."""
        x = np.abs(np.asarray(x, np.float64))
        y = np.asarray(y, np.float64)
        z = np.asarray(z, np.float64)
        F = np.full(x.shape, LONGE_VAL, np.float64)
        for op in self.ops:
            sinal, prim, k, par, g = op
            if grupos is not None and g not in grupos:
                continue
            m = k + 0.02
            dentro = ((y > prim.lo[1] - m) & (y < prim.hi[1] + m) & (z > prim.lo[2] - m) & (z < prim.hi[2] + m)
                      & (x < prim.hi[0] + m))
            if not par:
                dentro &= x > prim.lo[0] - m
            idx = np.nonzero(dentro)[0]
            if len(idx) == 0:
                continue
            F[idx] = self._aplica(F[idx], x[idx], y[idx], z[idx], op, 0)
        return F

    def grad(self, x, y, z, e=0.002, grupos=None):
        gx = self.em(x + e, y, z, grupos) - self.em(x - e, y, z, grupos)
        gy = self.em(x, y + e, z, grupos) - self.em(x, y - e, z, grupos)
        gz = self.em(x, y, z + e, grupos) - self.em(x, y, z - e, grupos)
        g = np.stack([gx, gy, gz], axis=1) / (2 * e)
        return g

    def projetar(self, P, passos=4, grupos=None):
        """Leva os pontos P (Nx3) para a superfície (F = 0) andando pelo gradiente."""
        P = np.array(P, np.float64)
        for _ in range(passos):
            f = self.em(P[:, 0], P[:, 1], P[:, 2], grupos)
            g = self.grad(P[:, 0], P[:, 1], P[:, 2], grupos=grupos)
            n2 = np.maximum((g * g).sum(1), 1e-6)
            P -= (np.clip(f, -0.03, 0.03) / n2)[:, None] * g
        return P


def espelhar(F):
    """Campo completo a partir da metade x > 0 (nós em ±h/2, ±3h/2, ...)."""
    return np.concatenate([F[::-1], F], axis=0)


def redes(F, origem, h):
    """Surface nets: devolve (vértices Nx3, quadriláteros Mx4) da superfície F = 0."""
    nx, ny, nz = F.shape
    S = F < 0
    qualquer = np.zeros((nx - 1, ny - 1, nz - 1), bool)
    todos = np.ones((nx - 1, ny - 1, nz - 1), bool)
    cantos = [(a, b, c) for a in (0, 1) for b in (0, 1) for c in (0, 1)]
    for a, b, c in cantos:
        s = S[a:nx - 1 + a, b:ny - 1 + b, c:nz - 1 + c]
        qualquer |= s
        todos &= s
    ativo = qualquer & ~todos
    I, J, K = np.nonzero(ativo)
    M = len(I)
    idx = np.full(ativo.shape, -1, np.int32)
    idx[I, J, K] = np.arange(M, dtype=np.int32)
    val = {c: F[I + c[0], J + c[1], K + c[2]].astype(np.float64) for c in cantos}
    soma = np.zeros((M, 3))
    cont = np.zeros(M)
    for c0 in cantos:
        for eixo in range(3):
            if c0[eixo] == 1:
                continue
            c1 = tuple(1 if e == eixo else c0[e] for e in range(3))
            v0, v1 = val[c0], val[c1]
            m = (v0 < 0) != (v1 < 0)
            t = np.where(m, v0 / np.where(m, v0 - v1, 1.0), 0.0)
            for e in range(3):
                soma[:, e] += np.where(m, c0[e] + (t if e == eixo else 0.0), 0.0)
            cont += m
    V = np.asarray(origem)[None, :] + (np.stack([I, J, K], 1) + soma / cont[:, None]) * h
    quads = []
    # arestas em x
    m = S[:-1, 1:-1, 1:-1] != S[1:, 1:-1, 1:-1]
    i, j, k = np.nonzero(m)
    j += 1
    k += 1
    q = np.stack([idx[i, j - 1, k - 1], idx[i, j, k - 1], idx[i, j, k], idx[i, j - 1, k]], 1)
    inv = ~S[i, j, k]
    q[inv] = q[inv][:, ::-1]
    quads.append(q)
    # arestas em y
    m = S[1:-1, :-1, 1:-1] != S[1:-1, 1:, 1:-1]
    i, j, k = np.nonzero(m)
    i += 1
    k += 1
    q = np.stack([idx[i - 1, j, k - 1], idx[i - 1, j, k], idx[i, j, k], idx[i, j, k - 1]], 1)
    inv = ~S[i, j, k]
    q[inv] = q[inv][:, ::-1]
    quads.append(q)
    # arestas em z
    m = S[1:-1, 1:-1, :-1] != S[1:-1, 1:-1, 1:]
    i, j, k = np.nonzero(m)
    i += 1
    j += 1
    q = np.stack([idx[i - 1, j - 1, k], idx[i, j - 1, k], idx[i, j, k], idx[i - 1, j, k]], 1)
    inv = ~S[i, j, k]
    q[inv] = q[inv][:, ::-1]
    quads.append(q)
    Q = np.concatenate(quads)
    return V, Q
