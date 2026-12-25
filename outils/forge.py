"""Atelier du décor : fabrique `assets/nature` à partir de photos et modèles CC0 de Poly Haven.

blender -b --python-exit-code 1 -P outils/forge.py -- SOURCES SORTIE [sols] [feuilles] [arbres] [plantes] [roches]
SOURCES : un dossier par élément Poly Haven (diff.jpg, nor.jpg, arm.jpg, disp.jpg, ou m.gltf et ses textures).
CERCLES_NUMPY : dossier de numpy, si le Python de Blender ne l'a pas.
"""
import glob, json, math, os, struct, sys
if os.environ.get("CERCLES_NUMPY"):
    sys.path.insert(0, os.environ["CERCLES_NUMPY"])
import bpy
import numpy as np

SRC, DST, *QUOI = sys.argv[sys.argv.index("--") + 1:]
TAU = 2 * math.pi
os.makedirs(DST, exist_ok=True)


# --- Images -----------------------------------------------------------------

def lire(chemin):
    """Image en tableau (haut en premier), valeurs brutes de 0 à 1."""
    im = bpy.data.images.load(chemin)
    im.colorspace_settings.name = "Non-Color"
    l, h = im.size
    a = np.empty(l * h * 4, np.float32)
    im.pixels.foreach_get(a)
    bpy.data.images.remove(im)
    return a.reshape(h, l, 4)[::-1].copy()


def ecrire(a, nom, qualite=90):
    h, l = a.shape[:2]
    png = nom.endswith(".png")
    im = bpy.data.images.new("s", l, h, alpha=png)
    im.colorspace_settings.name = "Non-Color"
    im.alpha_mode = "STRAIGHT"
    b = np.ones((h, l, 4), np.float32)
    b[..., :a.shape[2]] = a
    im.pixels.foreach_set(np.clip(b[::-1], 0, 1).ravel())
    im.file_format = "PNG" if png else "JPEG"
    im.save(filepath=os.path.join(DST, nom), quality=qualite)
    bpy.data.images.remove(im)


def demi(a):
    return (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]) / 4


def ilots(alpha, pas=4, mini=30):
    """Rectangles englobants des morceaux opaques, du plus grand au plus petit."""
    m = alpha[::pas, ::pas] > 0.4
    h, l = m.shape
    vu, boites = np.zeros_like(m), []
    for y, x in zip(*np.nonzero(m)):
        if vu[y, x]:
            continue
        pile, pts = [(y, x)], []
        vu[y, x] = True
        while pile:
            b, a = pile.pop()
            pts.append((b, a))
            for v, u in ((b + 1, a), (b - 1, a), (b, a + 1), (b, a - 1)):
                if 0 <= v < h and 0 <= u < l and m[v, u] and not vu[v, u]:
                    vu[v, u] = True
                    pile.append((v, u))
        if len(pts) >= mini:
            p = np.array(pts)
            (y0, x0), (y1, x1) = p.min(0) * pas, (p.max(0) + 1) * pas
            boites.append((len(pts), y0, y1, x0, x1))
    return [b[1:] for b in sorted(boites, reverse=True)]


def coller(toile, motif, ou, angle, ech, teinte=(1, 1, 1), pied=(0.5, 1.0), large=1.0):
    """Pose `motif` sur la toile : son pied en `ou`, sa pointe vers `angle` (0 = le haut)."""
    H, L = toile.shape[:2]
    h, l = motif.shape[:2]
    r = ech * math.hypot(h, l * large) + 2
    x0, x1 = max(int(ou[0] - r), 0), min(int(ou[0] + r), L)
    y0, y1 = max(int(ou[1] - r), 0), min(int(ou[1] + r), H)
    if x0 >= x1 or y0 >= y1:
        return
    X, Y = np.meshgrid(np.arange(x0, x1) - ou[0], np.arange(y0, y1) - ou[1])
    c, s = math.cos(angle), math.sin(angle)
    u = ((X * c + Y * s) / ech / large + pied[0] * l).astype(int)
    v = ((-X * s + Y * c) / ech + pied[1] * h).astype(int)
    ok = (u >= 0) & (u < l) & (v >= 0) & (v < h)
    m = motif[np.clip(v, 0, h - 1), np.clip(u, 0, l - 1)]
    a = np.where(ok, (m[..., 3] > 0.5).astype(np.float32), 0)[..., None]
    z = toile[y0:y1, x0:x1]
    # Une feuille posée dessus fait de l'ombre à celles du dessous.
    z[..., :3] = z[..., :3] * (1 - a) + m[..., :3] * np.array(teinte) * a
    z[..., 3:] = np.maximum(z[..., 3:], a)


def etaler(a, tours=24):
    """Prolonge la couleur sous le transparent, pour que les bords ne noircissent pas de loin."""
    c, p = a[..., :3] * (a[..., 3:] > 0.5), (a[..., 3:] > 0.5).astype(np.float32)
    for _ in range(tours):
        sc, sp = c.copy(), p.copy()
        for ax, d in ((0, 1), (0, -1), (1, 1), (1, -1)):
            sc += np.roll(c * p, d, ax)
            sp += np.roll(p, d, ax)
        neuf = (p == 0) & (sp > 0)
        c = np.where(neuf, sc / np.maximum(sp, 1), c)
        p = np.maximum(p, neuf.astype(np.float32))
    moy = c[p[..., 0] > 0].mean(0)
    return np.concatenate([np.where(p > 0, c, moy), a[..., 3:]], 2)


# --- Sols et matériaux --------------------------------------------------------

# L'ordre est celui des couches dans `src/matiere.rs`.
COUCHES = ["leafy_grass", "withered_grass", "forest_leaves_03", "dirt", "farm_soil", "sand_01", "mossy_rock", "rocky_gravel", "snow_02", "grass_path_2",
           "bark_brown_02", "weathered_planks", "wood_plank_wall", "clay_roof_tiles", "thatch_roof_angled", "white_rough_plaster", "old_stone_wall", "corrugated_iron_02",
           "pine_bark", "river_small_rocks"]


def sols():
    for k, n in enumerate(COUCHES):
        d = f"{SRC}/{n}/"
        c, nor, arm, disp = lire(d + "diff.jpg"), lire(d + "nor.jpg"), lire(d + "arm.jpg"), lire(d + "disp.jpg")
        ecrire(c[..., :3], f"sols/{k:02}_c.jpg", 88)
        h = disp[..., :1]
        a, b = np.percentile(h, [1, 99])
        h = np.clip((h - a) / max(b - a, 1e-3), 0, 1)
        # Normale (x, y) et rugosité ; à part, le relief et l'occlusion.
        ecrire(np.concatenate([nor[..., :2], arm[..., 1:2]], 2), f"sols/{k:02}_n.jpg", 92)
        ecrire(np.concatenate([h, arm[..., :1], h], 2), f"sols/{k:02}_h.jpg", 85)


# --- Rameaux : des feuilles photographiées, assemblées en branches -------------

def motifs(diff, alpha, choix=None):
    c, a = lire(f"{SRC}/{diff}"), lire(f"{SRC}/{alpha}")[..., :1]
    c = np.concatenate([c[..., :3], a], 2)
    b = ilots(a[..., 0])
    return [c[y0:y1, x0:x1] for (y0, y1, x0, x1) in (b if choix is None else [b[i] for i in choix])]


def debout(m, tours):
    return np.rot90(m, tours).copy()


def rameau(h, feuilles, n, ech, ecart, bois=(0.3, 0.24, 0.16), large=1.0, nus=False, etage=2):
    """Un rameau de 1024 de côté, pied en bas : tige courbe, brindilles, feuilles par couches."""
    T = np.zeros((1024, 1024, 4), np.float32)
    Y, X = np.mgrid[0:1024, 0:1024]

    def trait(a, b, r0, r1):
        a, b = np.array(a, float), np.array(b, float)
        d = b - a
        t = np.clip(((X - a[0]) * d[0] + (Y - a[1]) * d[1]) / (d @ d), 0, 1)
        e = np.hypot(X - a[0] - t * d[0], Y - a[1] - t * d[1])
        m = e < r0 + (r1 - r0) * t
        T[m, :3] = np.array(bois) * (0.8 + 0.4 * h.random())
        T[m, 3] = 1

    tige = [(512 + 40 * math.sin(k * 0.8 + h.random()), 1015 - k * 105) for k in range(9)]
    for k in range(8):
        trait(tige[k], tige[k + 1], 9 - k, 8 - k)
    bouts = [(tige[k], 0.0) for k in range(2, 9)]
    for k in range(1, 8):
        for s in (-1, 1):
            angle = s * (0.75 + 0.35 * h.random())
            lg = (330 - 26 * abs(k - 3)) * (0.8 + 0.3 * h.random())
            a = tige[k]
            b = (a[0] + math.sin(angle) * lg, a[1] - math.cos(angle) * lg)
            trait(a, b, 5, 2)
            for t in np.linspace(0.25, 1, 6):
                bouts.append(((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t), angle))
    if nus:
        for p, angle in bouts:
            for s in (-1, 1):
                q = (p[0] + math.sin(angle + s * 0.6) * 90, p[1] - math.cos(angle + s * 0.6) * 90)
                trait(p, q, 2.6, 1.6)
        return demi(T)
    for e in range(etage):
        ombre = 0.62 + 0.38 * e / max(etage - 1, 1)
        for i in h.permutation(len(bouts)):
            p, angle = bouts[i]
            for _ in range(n):
                f = feuilles[h.integers(len(feuilles))]
                v = ombre * (0.85 + 0.3 * h.random())
                coller(T, f, (p[0] + h.normal() * 8, p[1] + h.normal() * 8), angle + h.normal() * ecart, ech / f.shape[0] * (0.75 + 0.5 * h.random()),
                       (v * (0.94 + 0.12 * h.random()), v, v * (0.92 + 0.12 * h.random())), large=large)
    return demi(T)


def palme(h, feuilles):
    """Une palme entière : folioles étroites le long d'un rachis."""
    T = np.zeros((2048, 1024, 4), np.float32)
    for k in range(120):
        t = k / 119
        y = 1990 - t * 1800
        lg = 440 * math.sin(math.pi * (0.12 + 0.8 * t)) ** 0.7
        for s in (-1, 1):
            f = feuilles[h.integers(len(feuilles))]
            v = 0.75 + 0.35 * h.random()
            coller(T, f, (512, y), s * (1.25 - 0.75 * t + 0.08 * h.normal()), lg / f.shape[0], (v, v, v * 0.95), large=0.3)
    x = np.abs(np.arange(1024) - 512)
    for y in range(180, 2040):
        T[y, x < 3 + 6 * (y / 2048)] = (0.42, 0.45, 0.2, 1)
    return demi(T)


def quatre(l):
    return np.concatenate([np.concatenate(l[:2], 1), np.concatenate(l[2:], 1)], 0)


def feuilles():
    h = np.random.default_rng(4)
    # Feuilles seules de la planche, relevées à la main, pétiole à droite : on les redresse.
    c = lire(f"{SRC}/tree_small_02/textures/tree_small_02_leaves_diff_1k.jpg")[..., :3]
    c = np.concatenate([c * np.array([1.15, 1.08, 0.72]), lire(f"{SRC}/tree_small_02/leaves_alpha.png")[..., :1]], 2)
    ovales = [debout(c[y0:y1, x0:x1], 3) for x0, x1, y0, y1 in ((32, 192, 188, 290), (62, 226, 322, 414), (44, 200, 618, 710), (290, 436, 934, 1000), (270, 436, 788, 870), (244, 420, 424, 514))]
    longues = [m for m in motifs("shrub_02/textures/shrub_02_diff_1k.jpg", "shrub_02/alpha.png") if m.shape[0] > m.shape[1] * 1.6 and m.shape[0] < 700 and m[..., 1][m[..., 3] > 0.5].mean() > m[..., 0][m[..., 3] > 0.5].mean()]
    vernies = [m for m in motifs("island_tree_02/textures/island_tree_02_leaves_diff_1k.jpg", "island_tree_02/leaves_alpha.png") if m.shape[0] > 200]
    print("feuilles", len(ovales), len(longues), len(vernies))
    ecrire(etaler(quatre([rameau(h, ovales, 2, 88, 0.8) for _ in range(4)])), "feuilles_chene.png")
    ecrire(etaler(quatre([rameau(h, longues, 2, 175, 0.55, large=0.75) for _ in range(4)])), "feuilles_olivier.png")
    ecrire(etaler(quatre([rameau(h, vernies, 2, 145, 0.8) for _ in range(4)])), "feuilles_tropiques.png")
    ecrire(etaler(quatre([rameau(h, [], 0, 1, 1, nus=True) for _ in range(4)])), "branchettes.png")
    p = palme(h, vernies)
    ecrire(etaler(np.concatenate([p, palme(h, vernies)], 1)), "palmes.png")
    # Sapin : les rameaux sont déjà entiers sur la photo.
    b = [m for m in motifs("fir_sapling_medium/textures/fir_sapling_medium_twigs_diff_1k.jpg", "fir_sapling_medium/twigs_alpha.png") if m.shape[0] < 500 and 100 < m.shape[1] < 400 and m.shape[0] > 120][:4]
    print("sapin", [m.shape for m in b])
    cases = []
    for k in range(4):
        T = np.zeros((1024, 1024, 4), np.float32)
        for angle, y, e in ((0, 1000, 1.0), (-0.75, 900, 0.72), (0.75, 860, 0.72), (-0.65, 640, 0.6), (0.65, 600, 0.6), (0, 640, 0.85)):
            m = b[h.integers(len(b))]
            v = 0.8 + 0.35 * h.random()
            coller(T, m, (512, y), angle, 640 * e / m.shape[0], (v, v, v))
        cases.append(demi(T))
    ecrire(etaler(quatre(cases)), "feuilles_sapin.png")


# --- Maillages ------------------------------------------------------------------

class Forme:
    """Sommets accumulés d'une matière. Couleur : ombre propre, souplesse au vent, hasard."""

    def __init__(self):
        self.p, self.n, self.t, self.c, self.i, self.k = [], [], [], [], [], 0

    def ajouter(self, p, n, t, c, i):
        self.p.append(np.asarray(p, np.float32)), self.n.append(np.asarray(n, np.float32)), self.t.append(np.asarray(t, np.float32))
        self.c.append(np.asarray(c, np.float32)), self.i.append(np.asarray(i, np.uint32) + self.k)
        self.k += len(p)

    def tube(self, pts, rayons, cotes, vent, tuile=1.0):
        pts = np.asarray(pts, float)
        v0, P, N, T, C = 0.0, [], [], [], []
        ref = np.array([0.31, 0.0, 0.95])
        for k, q in enumerate(pts):
            d = pts[min(k + 1, len(pts) - 1)] - pts[max(k - 1, 0)]
            d /= np.linalg.norm(d) + 1e-9
            a = np.cross(d, ref)
            a /= np.linalg.norm(a) + 1e-9
            b = np.cross(d, a)
            if k:
                v0 += np.linalg.norm(q - pts[k - 1])
            for s in range(cotes + 1):
                w = TAU * s / cotes
                n = a * math.cos(w) + b * math.sin(w)
                P.append(q + n * rayons[k]), N.append(n), T.append((s / cotes * max(1, round(rayons[0] * 5 * tuile)), v0 * tuile)), C.append((1, vent[k], 0.5, 1))
        m = cotes + 1
        I = [(k * m + s, k * m + s + 1, (k + 1) * m + s, k * m + s + 1, (k + 1) * m + s + 1, (k + 1) * m + s) for k in range(len(pts) - 1) for s in range(cotes)]
        self.ajouter(P, N, T, C, np.array(I).ravel())


def glb(nom, formes):
    """Écrit un .glb d'un seul maillage, une primitive par matière."""
    blob, vues, accs, prims = b"", [], [], []

    def acc(a, typ, comp, bornes=False):
        nonlocal blob
        blob += b"\0" * (-len(blob) % 4)
        vues.append({"buffer": 0, "byteOffset": len(blob), "byteLength": a.nbytes})
        blob += a.tobytes()
        d = {"bufferView": len(vues) - 1, "componentType": comp, "count": len(a), "type": typ}
        if bornes:
            d |= {"min": a.min(0).tolist(), "max": a.max(0).tolist()}
        accs.append(d)
        return len(accs) - 1

    total = 0
    for f in formes:
        i = np.concatenate(f.i).astype(np.uint32)
        total += len(i) // 3
        at = {"POSITION": acc(np.concatenate(f.p), "VEC3", 5126, True), "NORMAL": acc(np.concatenate(f.n), "VEC3", 5126), "TEXCOORD_0": acc(np.concatenate(f.t), "VEC2", 5126), "COLOR_0": acc(np.concatenate(f.c), "VEC4", 5126)}
        prims.append({"attributes": at, "indices": acc(i, "SCALAR", 5125), "material": len(prims)})
    blob += b"\0" * (-len(blob) % 4)
    j = json.dumps({"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}], "meshes": [{"primitives": prims}], "materials": [{} for _ in prims],
                    "buffers": [{"byteLength": len(blob)}], "bufferViews": vues, "accessors": accs}).encode()
    j += b" " * (-len(j) % 4)
    os.makedirs(os.path.dirname(f"{DST}/{nom}"), exist_ok=True)
    with open(f"{DST}/{nom}.glb", "wb") as s:
        s.write(struct.pack("<4sII", b"glTF", 2, 28 + len(j) + len(blob)) + struct.pack("<II", len(j), 0x4E4F534A) + j + struct.pack("<II", len(blob), 0x004E4942) + blob)
    print(f"  {nom} : {total} triangles")


def unit(v):
    return v / (np.linalg.norm(v, axis=-1, keepdims=True) + 1e-9)


def carte(f, h, pied, dirv, taille, centre, rayon, quart, large=1.0, plis=1, retombe=0.0):
    """Un rameau : un ruban plié, normales tournées vers l'extérieur du houppier pour un éclairage doux."""
    d = unit(dirv)
    cote = np.cross(d, unit(h.normal(size=3)))
    cote = unit(cote)
    u0, v0 = (quart % 2) * 0.5, (quart // 2) * 0.5
    P, N, T, C, I = [], [], [], [], []
    phase = h.random()
    for k in range(plis + 1):
        t = k / plis
        m = pied + d * taille * t - np.array([0, 1, 0]) * retombe * t * t * taille
        for s in (-0.5, 0.5):
            p = m + cote * s * taille * large
            ext = (p - centre) / rayon
            prof = min(np.linalg.norm(ext), 1.0)
            P.append(p), N.append(unit(ext + np.array([0, 0.35, 0]) + d * 0.25)), T.append((u0 + (s + 0.5) * 0.5, v0 + 0.5 * (1 - t)))
            C.append((0.42 + 0.58 * prof ** 1.6 * (0.8 + 0.2 * max(ext[1], 0)), 0.5 + 0.5 * t, phase, 1))
    for k in range(plis):
        a = 2 * k
        I += [a, a + 1, a + 2, a + 1, a + 3, a + 2]
    f.ajouter(P, N, T, C, I)


def arbre(graine, haut, tronc, branches, houppier, cartes, taille, lod, tordu=0.12, bas=0.35, nus=False, retombe=0.15, large=1.0):
    """Feuillu : tronc, charpentières, rameaux secondaires, puis cartes de feuillage au bout."""
    h = np.random.default_rng(graine)
    bois, vert = Forme(), Forme()
    cotes = 9 if lod == 0 else 5
    axe = [np.zeros(3)]
    for k in range(1, 8):
        axe.append(np.array([h.normal() * tordu * k / 4, haut * 0.72 * k / 7, h.normal() * tordu * k / 4]))
    ray = [tronc * (1.5 if k == 0 else 1.0) * (1 - 0.8 * k / 7) for k in range(8)]
    bois.tube(axe, ray, cotes, [0.02 * k for k in range(8)])
    centre, rayon = np.array([0, haut * (bas + 1) / 2, 0]), np.array([houppier, haut * (1 - bas) / 2 * 1.08, houppier])
    bouts = []
    for k in range(branches):
        t = bas * 0.85 + (0.98 - bas * 0.85) * (k / branches) ** 0.9
        a = k * 2.399 + h.normal() * 0.3
        i = min(t * 7, 6.99)
        o = axe[int(i)] * (1 - i % 1) + axe[int(i) + 1] * (i % 1)
        # On vise la surface de l'ellipsoïde du houppier.
        el = -0.35 + 1.75 * (k / branches)
        but = centre + rayon * np.array([math.cos(a) * math.cos(el), math.sin(el), math.sin(a) * math.cos(el)]) * (0.78 + 0.2 * h.random())
        pts = [o, o + (but - o) * 0.35 + np.array([0, -0.03, 0]) * haut, o + (but - o) * 0.7 + h.normal(size=3) * 0.05 * haut, but]
        r = max(ray[int(i)] * 0.5, tronc * 0.12)
        bois.tube(pts, [r, r * 0.7, r * 0.45, r * 0.15], 6 if lod == 0 else 3, [0.05, 0.12, 0.25, 0.4])
        bouts += [(pts[1] * (1 - s) + pts[2] * s, but - o) for s in (0.5, 1.0)] + [(pts[2] * 0.5 + but * 0.5, but - o), (but, but - o)]
        if lod == 0:
            for _ in range(3):
                s = h.random()
                q = pts[1] * (1 - s) + pts[2] * s
                e = q + (but - o) * 0.3 + h.normal(size=3) * houppier * 0.28
                bois.tube([q, (q + e) / 2 + h.normal(size=3) * 0.02 * haut, e], [r * 0.35, r * 0.22, r * 0.08], 4, [0.15, 0.3, 0.45])
                bouts.append((e, e - q))
    for k in range(cartes):
        o, d = bouts[k % len(bouts)]
        o = o + h.normal(size=3) * houppier * 0.13
        dv = unit(d) + h.normal(size=3) * 0.65 + unit(o - centre) * 0.7
        carte(vert, h, o, dv, taille * (0.75 + 0.5 * h.random()), centre, rayon, h.integers(4), large, 2 if lod == 0 else 1, retombe)
    return [bois, vert]


def conifere(graine, haut, tronc, largeur, etages, taille, lod, colonne=False):
    h = np.random.default_rng(graine)
    bois, vert = Forme(), Forme()
    bois.tube([(h.normal() * 0.02 * k, haut * k / 6, h.normal() * 0.02 * k) for k in range(7)], [tronc * (1.25 if k == 0 else 1) * (1 - 0.95 * k / 6) for k in range(7)], 8 if lod == 0 else 5, [0.03 * k for k in range(7)], 1.0)
    for e in range(etages):
        t = (e + 0.6) / etages
        y = haut * (0.1 + 0.88 * t)
        r = largeur * ((1 - t) ** 0.8 * 1.0 + 0.04) if not colonne else largeur * (0.35 + 0.65 * math.sin(math.pi * min(t + 0.18, 1)) ** 0.6)
        nb = max(5, int((9 if lod == 0 else 8) * (0.45 + 0.75 * (1 - t))))
        for k in range(nb):
            a = TAU * k / nb + e * 1.3 + h.normal() * 0.15
            d = np.array([math.cos(a), (0.15 - 0.45 * (1 - t)) if not colonne else 1.6, math.sin(a)])
            lg = r * (0.8 + 0.35 * h.random())
            o = np.array([0, y + h.normal() * haut * 0.012, 0])
            if lod == 0 and not colonne:
                bois.tube([o, o + unit(d) * lg * 0.8], [tronc * 0.16 * (1.1 - t), tronc * 0.04], 4, [0.1, 0.4])
            pas = 1 if colonne else max(1, round(lg / taille * (1.5 if lod == 0 else 1.0)))
            for s in range(pas):
                q = o + unit(d) * lg * (s + 0.15) / pas if not colonne else o + np.array([math.cos(a), 0, math.sin(a)]) * r * 0.55
                g = taille * (0.85 + 0.35 * h.random()) * (0.55 + 0.45 * (1 - t) if not colonne else 1)
                for v in ((-0.5, 0.5) if (lod == 0 and s < pas - 1) else (0,)):
                    w = a + v + h.normal() * 0.12
                    dd = np.array([math.cos(w), d[1] * 0.6 if not colonne else 1.5, math.sin(w)])
                    f = Forme()
                    carte(f, h, q, dd, g, np.array([0, y - 0.3 * haut * 0.1, 0]), np.array([r, haut * 0.2, r]) * 1.05, h.integers(4), 0.95, 2 if lod == 0 else 1, 0.12)
                    # Les rameaux d'un conifère sont étalés à plat.
                    if not colonne:
                        c = unit(np.cross(unit(dd), [0, 1, 0]))
                        # Pas tout à fait à plat : de côté, l'arbre doit rester plein.
                        roule = (0.35 if lod == 0 else 0.75) * (1 if (k + s + (v > 0)) % 2 else -1)
                        c = c * math.cos(roule) + np.cross(c, unit(dd)) * math.sin(roule)
                        p = f.p[0]
                        for n in range(0, len(p), 2):
                            m = (p[n] + p[n + 1]) / 2
                            p[n], p[n + 1] = m - c * g * 0.48, m + c * g * 0.48
                    f.c[0][:, 0] *= 0.55 + 0.45 * (s + 1) / pas
                    vert.ajouter(f.p[0], f.n[0], f.t[0], f.c[0], f.i[0])
    # La flèche.
    for w in (0.0, 1.57):
        f = Forme()
        carte(f, h, np.array([0, haut * 0.9, 0]), np.array([0.01, 1, 0.01]), taille * 0.8, np.array([0, haut * 0.9, 0]), np.ones(3), 0, 0.8)
        vert.ajouter(f.p[0], f.n[0], f.t[0], f.c[0], f.i[0])
    return [bois, vert]


def palmier(graine, haut, lod):
    h = np.random.default_rng(graine)
    bois, vert = Forme(), Forme()
    courbe = [np.array([0.16 * haut * (k / 10) ** 2 * math.cos(graine), haut * k / 10, 0.16 * haut * (k / 10) ** 2 * math.sin(graine)]) for k in range(11)]
    bois.tube(courbe, [0.17 * (1.5 if k == 0 else 1) * (1 - 0.35 * k / 10) for k in range(11)], 9 if lod == 0 else 5, [0.03 * k for k in range(11)])
    cime = courbe[-1]
    nb = 20 if lod == 0 else 12
    seg = 7 if lod == 0 else 4
    for k in range(nb):
        a, el = k * 2.399, 1.15 - 1.5 * k / nb
        lg = 2.1 * (0.8 + 0.3 * h.random())
        P, N, T, C, I = [], [], [], [], []
        plan = np.array([math.cos(a), 0, math.sin(a)])
        cote = np.array([-math.sin(a), 0, math.cos(a)])
        q, u0 = cime.copy(), 0.5 * (k % 2)
        for s in range(seg + 1):
            t = s / seg
            e = el - 1.5 * t
            d = plan * math.cos(e) + np.array([0, math.sin(e), 0])
            haut_l = np.cross(cote, d) * -1
            if haut_l[1] < 0:
                haut_l = -haut_l
            for x, uu in ((-0.5, 0.0), (0, 0.25), (0.5, 0.5)):
                P.append(q + cote * x * 1.0 - haut_l * abs(x) * 0.4), N.append(unit(haut_l + cote * x * 0.6)), T.append((u0 + uu, 1 - t))
                C.append((0.6 + 0.4 * t, 0.3 + 0.7 * t, (k * 0.37) % 1, 1))
            q = q + d * lg / seg
        for s in range(seg):
            for x in (0, 1):
                b = s * 3 + x
                I += [b, b + 1, b + 3, b + 1, b + 4, b + 3]
        vert.ajouter(P, N, T, C, I)
    return [bois, vert]


def arbres():
    for v, g in enumerate((3, 8, 15)):
        for lod in (0, 1):
            pl = 1 if lod == 0 else 0.3
            gros = 1 if lod == 0 else 1.75
            glb(f"arbres/chene{v}_{lod}", arbre(g, 4.6 + 0.5 * v, 0.17, 13, 1.75 + 0.1 * v, int(430 * pl), 0.85 * gros, lod))
            glb(f"arbres/olivier{v}_{lod}", arbre(g + 30, 3.0 + 0.3 * v, 0.2, 10, 1.5, int(380 * pl), 0.62 * gros, lod, tordu=0.3, bas=0.38))
            glb(f"arbres/tropique{v}_{lod}", arbre(g + 60, 5.2 + 0.5 * v, 0.19, 12, 1.9, int(400 * pl), 0.95 * gros, lod, bas=0.5))
            glb(f"arbres/sapin{v}_{lod}", conifere(g + 90, 5.4 + 0.7 * v, 0.14, 1.35 + 0.12 * v, 17 if lod == 0 else 15, 0.75 if lod == 0 else 1.05, lod))
            glb(f"arbres/cypres{v}_{lod}", conifere(g + 120, 4.6 + 0.6 * v, 0.12, 0.5, 22 if lod == 0 else 12, 0.62 if lod == 0 else 0.95, lod, True))
            glb(f"arbres/palmier{v}_{lod}", palmier(g, 4.2 + 0.8 * v, lod))


# --- Plantes basses et roches, tirées des modèles -------------------------------

def charger(nom):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=f"{SRC}/{nom}/m.gltf")
    return sorted((o for o in bpy.context.scene.objects if o.type == "MESH"), key=lambda o: o.name)


def tirer(o, cible, pieds=True, ech=1.0, souple=1.0):
    """Maillage d'un objet, allégé à `cible` triangles, pied à l'origine."""
    bpy.context.view_layer.objects.active = o
    n = sum(len(p.vertices) - 2 for p in o.data.polygons)
    if n > cible:
        m = o.modifiers.new("d", "DECIMATE")
        m.ratio = cible / n
    d = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    d.calc_loop_triangles()
    lt = d.loop_triangles
    li = np.empty(len(lt) * 3, np.int32)
    lt.foreach_get("loops", li)
    vi = np.empty(len(d.loops), np.int32)
    d.loops.foreach_get("vertex_index", vi)
    co = np.empty(len(d.vertices) * 3, np.float32)
    d.vertices.foreach_get("co", co)
    nn = np.empty(len(d.loops) * 3, np.float32)
    d.corner_normals.foreach_get("vector", nn)
    uv = np.empty(len(d.loops) * 2, np.float32)
    d.uv_layers.active.data.foreach_get("uv", uv)
    co, nn, uv = co.reshape(-1, 3)[vi], nn.reshape(-1, 3), uv.reshape(-1, 2)
    # Blender a l'axe Z en haut, le jeu l'axe Y.
    p = np.stack([co[:, 0], co[:, 2], -co[:, 1]], 1) * ech
    q = np.stack([nn[:, 0], nn[:, 2], -nn[:, 1]], 1)
    mi, ma = p.min(0), p.max(0)
    p -= np.array([(mi[0] + ma[0]) / 2, mi[1] if pieds else 0, (mi[2] + ma[2]) / 2])
    t = np.stack([uv[:, 0], 1 - uv[:, 1]], 1)
    H = max(p[:, 1].max(), 1e-3)
    c = np.stack([0.45 + 0.55 * np.clip(p[:, 1] / H, 0, 1), souple * np.clip(p[:, 1] / H, 0, 1), np.full(len(p), 0.5), np.ones(len(p))], 1)
    # Sommets identiques réunis.
    cle = np.round(np.concatenate([p, q, t], 1), 5)
    _, un, inv = np.unique(cle, axis=0, return_index=True, return_inverse=True)
    f = Forme()
    f.ajouter(p[un], q[un], t[un], c[un], inv.ravel()[li])
    return f


def image_plante(nom, sortie, diff=None, alpha="alpha.png"):
    c = lire(diff or glob.glob(f"{SRC}/{nom}/textures/*diff*")[0])
    a = lire(f"{SRC}/{nom}/{alpha}")
    ecrire(np.concatenate([c[..., :3], a[..., :1]], 2), sortie)


def plantes():
    for nom, court, choix, cible, ech in [("shrub_02", "buisson", (0, 1, 3), 2600, 0.62), ("fern_02", "fougere", (0, 1, 2), 1500, 0.75), ("nettle_plant", "ortie", (0, 1, 2), 900, 0.6),
                                         ("dandelion_01", "pissenlit", (0, 1, 2), 420, 1.0), ("flower_gazania", "gazania", (0, 1, 2), 700, 0.9), ("weed_plant_02", "herbe_folle", (0, 1, 2), 500, 1.0),
                                         ("periwinkle_plant", "pervenche", (0, 1, 2), 900, 0.9), ("wild_rooibos_bush", "genet", (0, 1, 2), 2600, 0.8), ("shrub_sorrel_01", "oseille", (0, 1, 2), 500, 1.0)]:
        o = charger(nom)
        print(nom, [(x.name, len(x.data.polygons), [round(v, 2) for v in x.dimensions]) for x in o][:8])
        for k, i in enumerate(choix):
            glb(f"plantes/{court}{k}", [tirer(o[i % len(o)], cible, ech=ech)])
        if os.path.exists(f"{SRC}/{nom}/alpha.png"):
            image_plante(nom, f"plantes/{court}.png")
        else:
            ecrire(lire(glob.glob(f"{SRC}/{nom}/textures/*diff*")[0])[..., :3], f"plantes/{court}.png")


def roches():
    for nom, court, choix, cible, ech in [("rock_moss_set_01", "roche", (0, 3, 5), 1800, 0.42), ("tree_stump_01", "souche", (0,), 1600, 0.6), ("dead_tree_trunk", "tronc", (0,), 1800, 0.6),
                                         ("wooden_barrels_01", "tonneau", (0,), 2400, 1.0)]:
        o = charger(nom)
        for k, i in enumerate(choix):
            glb(f"roches/{court}{k}", [tirer(o[i % len(o)], cible, ech=ech, souple=0)])
        t = f"{SRC}/{nom}/textures/"
        ecrire(lire(glob.glob(t + "*diff*")[0])[..., :3], f"roches/{court}_c.jpg")
        ecrire(lire(glob.glob(t + "*nor*")[0])[..., :3], f"roches/{court}_n.jpg", 92)


for q in QUOI or ["sols", "feuilles", "arbres", "plantes", "roches"]:
    print("==", q)
    globals()[q]()
