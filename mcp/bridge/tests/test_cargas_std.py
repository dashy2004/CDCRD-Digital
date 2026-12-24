import pytest

from cargas_std import impacto, perfil_hs

TON = 9.80665


def momento_camion(p: dict, luz: float) -> float:
    """Maximo en una luz simple con los ejes a la separacion minima, barriendo posiciones."""
    s = p["camion_sep_m"][0]
    ejes = list(zip((0.0, s, 2 * s), p["camion_kN"]))

    def en(x, pos):
        return sum(q * (a * (luz - x) / luz if a <= x else x * (luz - a) / luz)
                   for d, q in ejes if 0 <= (a := pos + d) <= luz)
    return max(en(i * luz / 400, j * luz / 400) for i in range(160, 241) for j in range(401))


def test_hs20_en_40_m_coincide_con_el_calculo_publicado():
    """288.3 y 272.1 t.m por carril, sin impacto (calculo independiente de otra sesion)."""
    p = perfil_hs("HS20-44")
    assert momento_camion(p, 40.0) / TON == pytest.approx(288.3, rel=0.002)
    carril = p["carril_kN_m"] * 40**2 / 8 + p["puntual_momento_kN"] * 40 / 4
    assert carril / TON == pytest.approx(272.1, rel=0.002)


def test_hs25_es_1_25_veces_hs20():
    a, b = perfil_hs("HS20-44"), perfil_hs("HS25-44")
    for k in ("carril_kN_m", "puntual_momento_kN", "puntual_cortante_kN"):
        assert b[k] == pytest.approx(1.25 * a[k])
    assert b["camion_kN"] == pytest.approx([1.25 * v for v in a["camion_kN"]])


def test_impacto_y_nombre_obligatorio():
    assert impacto(40.0) == pytest.approx(0.195, abs=0.001)
    assert impacto(5.0) == 0.30
    for malo in ("", "HS20", "HL-93"):
        with pytest.raises(ValueError):
            perfil_hs(malo)
    with pytest.raises(ValueError):
        impacto(0)
