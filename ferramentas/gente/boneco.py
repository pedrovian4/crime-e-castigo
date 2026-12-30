"""Gera um boneco de caixas com esqueleto (glTF binário) para testar o carregador de corpos
sem depender dos modelos de verdade: mesmos nomes de ossos, ossos girados como os do Blender.

Uso: python ferramentas/gente/boneco.py assets/gente-teste/operario1.glb
"""
import json, struct, sys
import numpy as np


def rot_x(a):
    c, s = np.cos(a), np.sin(a)
    return np.array([[1, 0, 0], [0, c, -s], [0, s, c]])


def rot_z(a):
    c, s = np.cos(a), np.sin(a)
    return np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])


def quat(m):
    w = np.sqrt(max(0, 1 + m[0, 0] + m[1, 1] + m[2, 2])) / 2
    if w > 1e-6:
        return [(m[2, 1] - m[1, 2]) / (4 * w), (m[0, 2] - m[2, 0]) / (4 * w), (m[1, 0] - m[0, 1]) / (4 * w), w]
    # Meia-volta: acha o eixo pela diagonal.
    eixo = np.sqrt(np.maximum(0, (np.diag(m) + 1) / 2))
    return [*eixo, 0.0]


ossos = []  # (nome, pai, posição local, rotação local 3x3)


def osso(nome, pai, em, giro=np.eye(3)):
    ossos.append((nome, pai, np.array(em, float), giro))
    return len(ossos) - 1


raiz = osso("Root", None, (0, 0, 0))
pelve = osso("pelvis", raiz, (0, 0.95, 0))
e1 = osso("spine_01", pelve, (0, 0.10, 0))
e2 = osso("spine_02", e1, (0, 0.15, 0))
e3 = osso("spine_03", e2, (0, 0.15, 0))
pescoco = osso("neck_01", e3, (0, 0.20, 0))
cabeca = osso("head", pescoco, (0, 0.10, 0))
for sufixo, lado in (("l", 1.0), ("r", -1.0)):
    clavicula = osso(f"clavicle_{sufixo}", e3, (0.05 * lado, 0.15, 0))
    deitado = rot_z(-lado * np.pi / 2)
    braco = osso(f"upperarm_{sufixo}", clavicula, (0.13 * lado, 0, 0), deitado)
    antebraco = osso(f"lowerarm_{sufixo}", braco, (0, 0.28, 0))
    osso(f"hand_{sufixo}", antebraco, (0, 0.26, 0))
    virado = rot_x(np.pi)
    coxa = osso(f"thigh_{sufixo}", pelve, (0.09 * lado, -0.05, 0), virado)
    canela = osso(f"calf_{sufixo}", coxa, (0, 0.42, 0))
    pe = osso(f"foot_{sufixo}", canela, (0, 0.40, 0))
    osso(f"ball_{sufixo}", pe, (0, 0.06, -0.13))

mundo = []
for nome, pai, em, giro in ossos:
    m = np.eye(4)
    m[:3, :3], m[:3, 3] = giro, em
    mundo.append(m if pai is None else mundo[pai] @ m)

pos, nor, uv, juntas, pesos, indices = [], [], [], [], [], []


def caixa(junta, a, b, largura, fundo):
    """Caixa do ponto a ao ponto b (espaço do modelo), toda presa a uma junta."""
    a, b = np.array(a, float), np.array(b, float)
    eixo = b - a
    comprimento = np.linalg.norm(eixo)
    y = eixo / comprimento
    x = np.cross(y, [0, 0, 1.0])
    if np.linalg.norm(x) < 1e-6:
        x = np.array([1.0, 0, 0])
    x /= np.linalg.norm(x)
    z = np.cross(x, y)
    faces = [(x, y, z), (-x, z, y), (y, z, x), (-y, x, z), (z, x, y), (-z, y, x)]
    meio = (a + b) / 2
    medida = {tuple(np.round(v, 6)): t for v, t in ((x, largura / 2), (y, comprimento / 2), (z, fundo / 2))}
    tam = lambda v: medida.get(tuple(np.round(v, 6)), medida.get(tuple(np.round(-v, 6))))
    for n, u, w in faces:
        base = len(pos)
        for su, sw in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            pos.append(meio + n * tam(n) + u * su * tam(u) + w * sw * tam(w))
            nor.append(n)
            uv.append((0.5 + 0.5 * su, 0.5 + 0.5 * sw))
            juntas.append((junta, 0, 0, 0))
            pesos.append((1.0, 0, 0, 0))
        tri = [base, base + 1, base + 2, base, base + 2, base + 3]
        # Sentido anti-horário visto de fora.
        if np.dot(np.cross(u, w), n) < 0:
            tri = [base, base + 2, base + 1, base, base + 3, base + 2]
        indices.extend(tri)


onde = lambda i: mundo[i][:3, 3]
nomes = [o[0] for o in ossos]
i = nomes.index
caixa(pelve, onde(pelve) - [0, 0.12, 0], onde(e1), 0.30, 0.18)
caixa(e1, onde(e1), onde(e2), 0.28, 0.17)
caixa(e2, onde(e2), onde(e3), 0.30, 0.18)
caixa(e3, onde(e3), onde(pescoco), 0.34, 0.19)
caixa(pescoco, onde(pescoco), onde(cabeca), 0.09, 0.09)
caixa(cabeca, onde(cabeca), onde(cabeca) + [0, 0.22, 0], 0.16, 0.19)
caixa(cabeca, onde(cabeca) + [0, 0.10, 0.09], onde(cabeca) + [0, 0.10, 0.13], 0.03, 0.04)  # nariz: mostra a frente
for s in "lr":
    caixa(i(f"upperarm_{s}"), onde(i(f"upperarm_{s}")), onde(i(f"lowerarm_{s}")), 0.09, 0.09)
    caixa(i(f"lowerarm_{s}"), onde(i(f"lowerarm_{s}")), onde(i(f"hand_{s}")), 0.07, 0.07)
    lado = 1 if s == "l" else -1
    caixa(i(f"hand_{s}"), onde(i(f"hand_{s}")), onde(i(f"hand_{s}")) + [0.16 * lado, 0, 0], 0.03, 0.08)
    caixa(i(f"thigh_{s}"), onde(i(f"thigh_{s}")), onde(i(f"calf_{s}")), 0.14, 0.14)
    caixa(i(f"calf_{s}"), onde(i(f"calf_{s}")), onde(i(f"foot_{s}")), 0.10, 0.10)
    caixa(i(f"foot_{s}"), onde(i(f"foot_{s}")) - [0, 0.04, 0.06], onde(i(f"ball_{s}")), 0.09, 0.07)
    caixa(i(f"ball_{s}"), onde(i(f"ball_{s}")), onde(i(f"ball_{s}")) + [0, 0, 0.07], 0.09, 0.04)

pos, nor, uv = np.array(pos, "<f4"), np.array(nor, "<f4"), np.array(uv, "<f4")
juntas, pesos, indices = np.array(juntas, "<u2"), np.array(pesos, "<f4"), np.array(indices, "<u2")
avesso = np.array([np.linalg.inv(m).T for m in mundo], "<f4")  # glTF guarda por colunas

blocos, vistas, acessores = b"", [], []


def acessor(dados, tipo, componente, alvo=None, limites=False):
    global blocos
    while len(blocos) % 4:
        blocos += b"\0"
    vista = {"buffer": 0, "byteOffset": len(blocos), "byteLength": dados.nbytes}
    if alvo:
        vista["target"] = alvo
    blocos += dados.tobytes()
    vistas.append(vista)
    a = {"bufferView": len(vistas) - 1, "componentType": componente, "count": len(dados), "type": tipo}
    if limites:
        a["min"], a["max"] = dados.min(0).tolist(), dados.max(0).tolist()
    acessores.append(a)
    return len(acessores) - 1


atributos = {
    "POSITION": acessor(pos, "VEC3", 5126, 34962, True),
    "NORMAL": acessor(nor, "VEC3", 5126, 34962),
    "TEXCOORD_0": acessor(uv, "VEC2", 5126, 34962),
    "JOINTS_0": acessor(juntas, "VEC4", 5123, 34962),
    "WEIGHTS_0": acessor(pesos, "VEC4", 5126, 34962),
}
a_indices = acessor(indices, "SCALAR", 5123, 34963)
a_avesso = acessor(avesso, "MAT4", 5126)

nos = []
for k, (nome, pai, em, giro) in enumerate(ossos):
    no = {"name": nome, "translation": em.tolist(), "rotation": [float(v) for v in quat(giro)]}
    filhos = [j for j, o in enumerate(ossos) if o[1] == k]
    if filhos:
        no["children"] = filhos
    nos.append(no)
nos.append({"name": "corpo", "mesh": 0, "skin": 0})
gltf = {
    "asset": {"version": "2.0"},
    "scene": 0,
    "scenes": [{"nodes": [0, len(ossos)]}],
    "nodes": nos,
    "meshes": [{"name": "corpo", "primitives": [{"attributes": atributos, "indices": a_indices, "material": 0}]}],
    "materials": [{"name": "pano", "pbrMetallicRoughness": {"baseColorFactor": [0.55, 0.42, 0.33, 1], "metallicFactor": 0, "roughnessFactor": 0.8}}],
    "skins": [{"joints": list(range(len(ossos))), "inverseBindMatrices": a_avesso, "skeleton": 0}],
    "accessors": acessores,
    "bufferViews": vistas,
    "buffers": [{"byteLength": len(blocos)}],
}
texto = json.dumps(gltf).encode()
texto += b" " * (-len(texto) % 4)
blocos += b"\0" * (-len(blocos) % 4)
with open(sys.argv[1], "wb") as saida:
    saida.write(struct.pack("<4sII", b"glTF", 2, 12 + 8 + len(texto) + 8 + len(blocos)))
    saida.write(struct.pack("<I4s", len(texto), b"JSON") + texto)
    saida.write(struct.pack("<I4s", len(blocos), b"BIN\0") + blocos)
print(f"{sys.argv[1]}: {len(pos)} vértices, {len(indices) // 3} triângulos, {len(ossos)} ossos")
