//! Pele, pano e o que o tempo faz com eles: quem tem frio fica de nariz vermelho, quem tem
//! medo empalidece, quem corre sua; a chuva escurece a roupa e a barra pega lama; o vento
//! mexe na saia.
//!
//! Nada disto é textura nova. Cada peça do corpo leva um número (`MeshTag`) que o shader lê:
//! o estado da pele e o vento que aquela pessoa sente, que é o do tempo menos o do próprio passo.

use bevy::{mesh::MeshTag, prelude::*};

use crate::{
    atmosfera::luz::Atmosfera,
    jogo::vida::Fase,
    povo::{
        elenco::Personagem,
        gente::Tipo,
        memoria::Atitude,
        multidao::{Estado, Pessoa},
    },
};

/// De que é feita cada peça do corpo, pelo nome do material no arquivo. Vai em
/// `Proprio::ajuste.w`, e o shader trata cada uma do seu jeito.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Parte {
    Pele = 1,
    /// Olhos, dentes, sobrancelhas: o material "rosto" dos modelos não é a pele do rosto.
    Olhos = 2,
    Pelos = 3,
    Roupa = 4,
    /// A malha de longe: tudo num material só.
    Inteiro = 5,
}

impl Parte {
    pub fn do_material(nome: &str) -> Option<Self> {
        let fim = nome.rsplit('_').next()?;
        Some(match fim {
            "pele" => Self::Pele,
            "rosto" => Self::Olhos,
            "pelos" => Self::Pelos,
            "roupa" => Self::Roupa,
            "longe" => Self::Inteiro,
            _ => return None,
        })
    }
}

/// Quanto o pano de um modelo é solto: saia e xale voam, calça e casaco quase nada.
pub fn frouxo(modelo: &str) -> f32 {
    const DE_SAIA: [&str; 10] = ["mulher", "senhora", "aliona", "dunia", "katerina", "lizavieta", "nastacia", "pulkheria", "sonia", "menina"];
    let prefixo = modelo.trim_end_matches(|c: char| c.is_ascii_digit());
    if DE_SAIA.contains(&prefixo) { 1.0 } else { 0.35 }
}

/// A chuva encharca a roupa em quarenta segundos de aguaceiro; o tempo seco a enxuga em três minutos.
pub fn molhar(molhado: f32, chuva: f32, dt: f32) -> f32 {
    let passo = if chuva > 0.05 { chuva.min(1.0) / 40.0 } else { -1.0 / 180.0 };
    (molhado + passo * dt).clamp(0.0, 1.0)
}

/// A lama da barra sobe com o chão molhado em poucos minutos e leva muito mais a sair.
pub fn enlamear(lama: f32, chao_molhado: f32, dt: f32) -> f32 {
    let alvo = chao_molhado.clamp(0.0, 1.0);
    let ritmo = if alvo > lama { 1.0 / 240.0 } else { 1.0 / 1500.0 };
    lama + (alvo - lama).clamp(-ritmo * dt, ritmo * dt)
}

/// O que se vê na pele de alguém, de 0 a 1.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Pele {
    /// Vermelho nas faces: frio, bebida, corrida, vergonha.
    pub rubor: f32,
    /// Cor que foge: medo, doença, fome.
    pub palidez: f32,
    /// Brilho de suor: calor, corrida, culpa.
    pub suor: f32,
}

impl Pele {
    /// A pele de alguém da rua: o que é dele (a idade, a bebida) e o que é do momento.
    pub fn de(tipo: Tipo, estado: Estado, atitude: Atitude, graus: f32, semente: f32) -> Self {
        let sorteio = (semente * 91.7).sin().abs();
        let mut pele = match tipo {
            Tipo::Velho => Pele { palidez: 0.2, ..default() },
            Tipo::Operario => Pele { rubor: 0.12, ..default() },
            Tipo::Menino => Pele { rubor: 0.15, ..default() },
            _ => Pele::default(),
        };
        // Um em dez homens feitos bebe, e isso se lê no nariz.
        if matches!(tipo, Tipo::Operario | Tipo::Velho | Tipo::Mercador) && sorteio < 0.1 {
            pele.rubor += 0.5;
        }
        // O frio de Petersburgo avermelha; o mormaço faz suar.
        pele.rubor += ((9.0 - graus) / 18.0).clamp(0.0, 0.5);
        pele.suor += ((graus - 21.0) / 10.0).clamp(0.0, 0.7);
        match estado {
            Estado::Fugindo => {
                pele.suor += 0.45;
                pele.palidez += 0.35;
            }
            Estado::Cambaleando => pele.rubor += 0.2,
            _ => {}
        }
        if atitude == Atitude::ComMedo {
            pele.palidez += 0.45;
        } else if atitude == Atitude::Hostil {
            pele.rubor += 0.25;
        }
        pele.limitada()
    }

    /// A do elenco: cada um traz a sua do romance.
    pub fn do_romance(quem: &str) -> Self {
        match quem {
            "marmieladov" => Pele { rubor: 0.75, suor: 0.3, ..default() },
            // As manchas vermelhas nas faces, de tísica.
            "katerina" => Pele { rubor: 0.55, palidez: 0.5, suor: 0.25 },
            "raskolnikov" => Pele { palidez: 0.5, suor: 0.35, ..default() },
            "sonia" | "lizavieta" => Pele { palidez: 0.35, ..default() },
            "aliona" => Pele { palidez: 0.45, ..default() },
            "porokh" | "mikolka" => Pele { rubor: 0.45, ..default() },
            "svidrigailov" | "lujin" => Pele { rubor: 0.2, ..default() },
            _ => Pele::default(),
        }
    }

    fn limitada(self) -> Self {
        Pele { rubor: self.rubor.clamp(0.0, 1.0), palidez: self.palidez.clamp(0.0, 1.0), suor: self.suor.clamp(0.0, 1.0) }
    }
}

/// O vento mais forte que cabe no número, em m/s.
const VENTO_MAX: f32 = 12.7;

/// Empacota o que o shader lê de cada pessoa: rubor (5 bits), palidez (4), suor (4), molhado (3)
/// e o vento que ela sente no plano do chão, em décimos de m/s (8 bits com sinal por eixo).
/// Zero é a pessoa neutra no ar parado, que é o que vale para toda malha sem marca.
pub fn marca(pele: Pele, molhado: f32, vento: Vec2) -> u32 {
    let parte = |v: f32, niveis: f32| (v.clamp(0.0, 1.0) * niveis).round() as u32;
    let eixo = |v: f32| ((v.clamp(-VENTO_MAX, VENTO_MAX) * 10.0).round() as i8) as u8 as u32;
    parte(pele.rubor, 31.0) | parte(pele.palidez, 15.0) << 5 | parte(pele.suor, 15.0) << 9 | parte(molhado, 7.0) << 13 | eixo(vento.x) << 16 | eixo(vento.y) << 24
}

/// O avesso de [`marca`], como o shader faz.
pub fn ler_marca(marca: u32) -> (Pele, f32, Vec2) {
    let parte = |desloca: u32, niveis: u32| ((marca >> desloca) & niveis) as f32 / niveis as f32;
    let eixo = |desloca: u32| ((marca >> desloca) & 255) as u8 as i8 as f32 * 0.1;
    (Pele { rubor: parte(0, 31), palidez: parte(5, 15), suor: parte(9, 15) }, parte(13, 7), Vec2::new(eixo(16), eixo(24)))
}

/// O vento que o pano de alguém sente: o do tempo menos o do próprio passo. Quem corre faz
/// o seu vento, e a saia vai para trás.
pub fn vento_no_pano(vento: Vec2, vel: Vec2) -> Vec2 {
    vento - vel
}

/// O pano demora a acompanhar: a saia continua um instante depois que a moça para.
pub const MOLA_DO_PANO: f32 = 0.35;

pub fn acompanhar(pano: Vec2, alvo: Vec2, dt: f32) -> Vec2 {
    pano + (alvo - pano) * (1.0 - (-dt / MOLA_DO_PANO).exp())
}

/// De que corpo é cada peça: é pela raiz que se chega ao dono.
#[derive(Component)]
pub struct DoCorpo(pub Entity);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, corar.after(Fase::Gente));
}

/// Passa a cada peça de corpo a marca do dono. Só escreve quando muda: uma marca nova é uma
/// peça a mandar de novo à placa.
fn corar(
    tempo: Res<Time>,
    atmosfera: Res<Atmosfera>,
    mut gente: Query<&mut Pessoa>,
    elenco: Query<&Personagem>,
    raizes: Query<&ChildOf>,
    mut pecas: Query<(&DoCorpo, &mut MeshTag)>,
) {
    let dt = tempo.delta_secs();
    for mut p in &mut gente {
        if p.recolhido {
            continue;
        }
        let pano = acompanhar(p.pano, vento_no_pano(atmosfera.vento, p.vel), dt);
        // Parado no ar parado o pano sossega de vez, e a marca para de mudar.
        p.pano = if pano.length_squared() < 0.0004 { Vec2::ZERO } else { pano };
        p.marca = marca(Pele::de(p.tipo, p.estado, p.atitude, atmosfera.graus, p.semente), atmosfera.gente_molhada, p.pano);
    }
    for (corpo, mut etiqueta) in &mut pecas {
        let Ok(dono) = raizes.get(corpo.0).map(ChildOf::parent) else { continue };
        let nova = match (gente.get(dono), elenco.get(dono)) {
            (Ok(p), _) => p.marca,
            (_, Ok(personagem)) => marca(Pele::do_romance(personagem.id()), atmosfera.gente_molhada, atmosfera.vento),
            // Cocheiro na boleia: o vento é o do coche, que não se sabe aqui.
            _ => marca(Pele::default(), atmosfera.gente_molhada, atmosfera.vento),
        };
        if etiqueta.value != nova {
            etiqueta.value = nova;
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn um_minuto_de_chuva_encharca_e_tres_de_sol_enxugam() {
        let mut molhado = 0.0;
        for _ in 0..240 {
            molhado = molhar(molhado, 1.0, 0.25);
        }
        assert!(molhado > 0.99, "depois de um minuto de aguaceiro: {molhado}");
        // Garoa molha devagar.
        let mut garoa = 0.0;
        for _ in 0..240 {
            garoa = molhar(garoa, 0.3, 0.25);
        }
        assert!((0.3..0.6).contains(&garoa), "depois de um minuto de garoa: {garoa}");
        for _ in 0..4 * 100 {
            molhado = molhar(molhado, 0.0, 0.25);
        }
        assert!(molhado > 0.3, "em cem segundos ainda não secou: {molhado}");
        for _ in 0..4 * 85 {
            molhado = molhar(molhado, 0.0, 0.25);
        }
        assert_eq!(molhado, 0.0);
    }

    #[test]
    fn a_lama_sobe_depressa_e_demora_a_sair() {
        let mut lama = 0.0;
        for _ in 0..240 {
            lama = enlamear(lama, 1.0, 1.0);
        }
        assert!(lama > 0.99);
        for _ in 0..240 {
            lama = enlamear(lama, 0.0, 1.0);
        }
        assert!(lama > 0.8, "quatro minutos depois da chuva a barra ainda está suja: {lama}");
        // Chão meio molhado, barra meio suja: não passa do alvo.
        let mut meia = 0.0;
        for _ in 0..2000 {
            meia = enlamear(meia, 0.5, 1.0);
        }
        assert!((meia - 0.5).abs() < 1e-4);
    }

    #[test]
    fn a_marca_guarda_e_devolve_o_que_o_shader_le() {
        for (pele, molhado, vento) in [
            (Pele::default(), 0.0, Vec2::ZERO),
            (Pele { rubor: 0.75, palidez: 0.2, suor: 1.0 }, 0.5, Vec2::new(-3.14, 6.2)),
            (Pele { rubor: 1.0, palidez: 1.0, suor: 0.0 }, 1.0, Vec2::new(40.0, -40.0)),
        ] {
            let (p, m, v) = ler_marca(marca(pele, molhado, vento));
            assert!((p.rubor - pele.rubor).abs() < 0.02 && (p.palidez - pele.palidez).abs() < 0.04 && (p.suor - pele.suor).abs() < 0.04, "{pele:?} voltou {p:?}");
            assert!((m - molhado).abs() < 0.08);
            assert!((v - vento.clamp(Vec2::splat(-VENTO_MAX), Vec2::splat(VENTO_MAX))).abs().max_element() < 0.051, "{vento} voltou {v}");
        }
        // Malha sem marca é gente neutra no ar parado.
        assert_eq!(marca(Pele::default(), 0.0, Vec2::ZERO), 0);
        assert_eq!(ler_marca(0), (Pele::default(), 0.0, Vec2::ZERO));
    }

    #[test]
    fn a_pele_diz_do_frio_do_medo_e_da_corrida() {
        let de = |tipo, estado, atitude, graus| Pele::de(tipo, estado, atitude, graus, 0.37);
        let amena = de(Tipo::Estudante, Estado::Andando, Atitude::Neutra, 16.0);
        assert_eq!(amena, Pele::default());
        let frio = de(Tipo::Estudante, Estado::Andando, Atitude::Neutra, -5.0);
        assert!(frio.rubor > 0.4 && frio.suor == 0.0);
        let calor = de(Tipo::Estudante, Estado::Andando, Atitude::Neutra, 29.0);
        assert!(calor.suor > 0.6 && calor.rubor == 0.0);
        let medo = de(Tipo::Mulher, Estado::Andando, Atitude::ComMedo, 16.0);
        assert!(medo.palidez > 0.4);
        let fuga = de(Tipo::Mulher, Estado::Fugindo, Atitude::ComMedo, 16.0);
        assert!(fuga.palidez > medo.palidez && fuga.suor > 0.4);
        // Nada passa de um, por mais que se some.
        let tudo = de(Tipo::Velho, Estado::Fugindo, Atitude::ComMedo, 40.0);
        assert!(tudo.palidez <= 1.0 && tudo.suor <= 1.0);
        // Alguns bebem, e não são as mulheres nem os meninos.
        let bebem = (0..400).filter(|&k| Pele::de(Tipo::Operario, Estado::Andando, Atitude::Neutra, 16.0, k as f32 * 0.731).rubor > 0.5).count();
        assert!((20..70).contains(&bebem), "{bebem} de 400 operários de nariz vermelho");
        assert!((0..400).all(|k| Pele::de(Tipo::Mulher, Estado::Andando, Atitude::Neutra, 16.0, k as f32 * 0.731).rubor == 0.0));
        assert!(Pele::do_romance("marmieladov").rubor > 0.7 && Pele::do_romance("katerina").palidez > 0.4);
    }

    #[test]
    fn quem_corre_faz_o_proprio_vento_e_o_pano_chega_atrasado() {
        // No ar parado, correndo para +x, o pano sente vento de frente.
        let alvo = vento_no_pano(Vec2::ZERO, Vec2::new(4.0, 0.0));
        assert_eq!(alvo, Vec2::new(-4.0, 0.0));
        // Com o vento pelas costas, na mesma velocidade, o pano sossega.
        assert_eq!(vento_no_pano(Vec2::new(4.0, 0.0), Vec2::new(4.0, 0.0)), Vec2::ZERO);
        let mut pano = Vec2::ZERO;
        let mut aos = Vec::new();
        for quadro in 1..=60 {
            pano = acompanhar(pano, alvo, 1.0 / 60.0);
            if [6, 21, 60].contains(&quadro) {
                aos.push(pano.x / alvo.x);
            }
        }
        // Um décimo de segundo: mal começou. Um terço: dois terços do caminho. Um segundo: chegou.
        assert!(aos[0] < 0.3 && (0.55..0.72).contains(&aos[1]) && aos[2] > 0.93, "{aos:?}");
    }

    #[test]
    fn cada_material_do_modelo_e_uma_parte() {
        assert_eq!(Parte::do_material("mulher1_pele"), Some(Parte::Pele));
        assert_eq!(Parte::do_material("mulher1_rosto"), Some(Parte::Olhos));
        assert_eq!(Parte::do_material("velho1_pelos"), Some(Parte::Pelos));
        assert_eq!(Parte::do_material("guarda1_roupa"), Some(Parte::Roupa));
        assert_eq!(Parte::do_material("guarda1_longe"), Some(Parte::Inteiro));
        assert_eq!(Parte::do_material("Material.001"), None);
        assert!(frouxo("mulher2") == 1.0 && frouxo("sonia") == 1.0 && frouxo("operario3") < 0.5 && frouxo("raskolnikov") < 0.5);
    }
}
