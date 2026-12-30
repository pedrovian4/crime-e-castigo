//! O casaco: quatro bolsos, um forro descosturado e, por dentro, o laço de pano para o machado.
//! Não há mochila. O que não cabe vai na mão, e o que estava na mão vai ao chão.
//!
//! Aqui só há dados e contas, sem Bevy: quem mostra o casaco aberto é `coisas.rs` e `eu.rs`.

use bevy::math::Vec2;
use serde::{Deserialize, Serialize};

use crate::jogo::eu::Item;

/// Onde uma peça pode ir. A mão direita não está aqui: é dela que as coisas vêm e para ela que vão.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Lugar {
    Direito,
    Esquerdo,
    /// Bolso de dentro: só coisa chata, e ninguém vê.
    Dentro,
    /// O laço costurado sob o braço esquerdo. Só o machado.
    Laco,
    /// Entre o pano e o forro. Coisa pequena, demorada de tirar, e a revista não acha.
    Forro,
    /// A mão esquerda, ou o braço, para o que não cabe em bolso nenhum.
    Esquerda,
    /// O buraco atrás do papel de parede, no cubículo. Só se alcança em casa.
    Buraco,
}

impl Default for Lugar {
    fn default() -> Self {
        Lugar::Direito
    }
}

impl Lugar {
    pub const TODOS: [Lugar; 7] = [Lugar::Direito, Lugar::Esquerdo, Lugar::Dentro, Lugar::Laco, Lugar::Forro, Lugar::Esquerda, Lugar::Buraco];
    /// A ordem das teclas 1 a 4.
    pub const TECLAS: [Lugar; 4] = [Lugar::Direito, Lugar::Esquerdo, Lugar::Dentro, Lugar::Laco];

    pub fn nome(self) -> &'static str {
        match self {
            Lugar::Direito => "bolso direito",
            Lugar::Esquerdo => "bolso esquerdo",
            Lugar::Dentro => "bolso de dentro",
            Lugar::Laco => "laço do machado",
            Lugar::Forro => "forro",
            Lugar::Esquerda => "mão esquerda",
            Lugar::Buraco => "buraco atrás do papel de parede",
        }
    }

    /// Onde o lugar aparece com o casaco aberto: x para a direita de quem veste, y para cima.
    pub fn ancora(self) -> Vec2 {
        match self {
            Lugar::Direito => Vec2::new(0.7, -0.55),
            Lugar::Esquerdo => Vec2::new(-0.7, -0.55),
            Lugar::Dentro => Vec2::new(-0.45, 0.35),
            Lugar::Laco => Vec2::new(-1.0, 0.1),
            Lugar::Forro => Vec2::new(0.5, 0.3),
            Lugar::Esquerda => Vec2::new(-0.15, -1.0),
            Lugar::Buraco => Vec2::new(0.1, 1.0),
        }
    }

    /// O lugar mais perto de onde a mão aponta.
    pub fn apontado(cursor: Vec2, em_casa: bool) -> Lugar {
        let perto = |l: &Lugar| l.ancora().distance_squared(cursor);
        Lugar::TODOS.into_iter().filter(|l| em_casa || *l != Lugar::Buraco).min_by(|a, b| perto(a).total_cmp(&perto(b))).unwrap_or_default()
    }

    /// Quanto cabe, em meios volumes.
    fn cabe(self) -> u8 {
        match self {
            Lugar::Direito | Lugar::Esquerdo => 6,
            Lugar::Dentro => 4,
            Lugar::Forro => 2,
            Lugar::Buraco => 20,
            Lugar::Laco | Lugar::Esquerda => 0,
        }
    }

    /// Segundos para a mão chegar lá e voltar com a peça.
    pub fn demora(self) -> f32 {
        match self {
            Lugar::Direito | Lugar::Esquerdo => 0.4,
            Lugar::Dentro => 0.9,
            Lugar::Laco => 0.7,
            Lugar::Forro => 4.0,
            Lugar::Buraco => 1.2,
            Lugar::Esquerda => 0.3,
        }
    }

    /// Quem passa vê o que está aqui (ou o volume que faz).
    pub fn a_vista(self) -> bool {
        matches!(self, Lugar::Esquerda)
    }

    /// A revista do guarda acha o que está aqui.
    pub fn revistado(self) -> bool {
        !matches!(self, Lugar::Forro | Lugar::Buraco)
    }
}

/// O tamanho de uma peça para os bolsos.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Volume {
    /// Em meios volumes: a maçã são 2, o pão 4, a garrafa 6.
    Bolso(u8),
    /// Só na mão ou debaixo do braço.
    Mao,
    /// Só no laço ou na mão.
    Machado,
}

pub fn volume(item: Item) -> Volume {
    match item {
        Item::Moeda => Volume::Bolso(0),
        Item::Laco | Item::Lenco => Volume::Bolso(1),
        Item::Tabaqueira => Volume::Bolso(2),
        Item::Relogio | Item::Maca => Volume::Bolso(2),
        Item::Pao | Item::Pedra | Item::Peixe => Volume::Bolso(4),
        Item::Garrafa => Volume::Bolso(6),
        Item::Repolho | Item::Lebre => Volume::Mao,
        Item::Machado => Volume::Machado,
    }
}

/// Coisa chata, que entra no bolso de dentro.
fn chata(item: Item) -> bool {
    matches!(item, Item::Relogio | Item::Moeda | Item::Laco | Item::Lenco | Item::Tabaqueira)
}

/// O que a peça carrega da sua história.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub struct Marcas {
    pub sangue: bool,
    pub molhada: bool,
    /// Não foi paga nem achada: tem dono.
    pub furtada: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Peca {
    pub item: Item,
    pub marcas: Marcas,
}

impl From<Item> for Peca {
    fn from(item: Item) -> Self {
        Peca { item, marcas: Marcas::default() }
    }
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Casaco {
    /// Em cada lugar, a última guardada é a primeira a sair.
    pecas: Vec<(Lugar, Peca)>,
    /// O laço só existe depois de costurado, em casa.
    pub laco_costurado: bool,
    /// O que a história deu e não coube em lugar nenhum: vai para a mão direita assim que der.
    pub sobra: Vec<Peca>,
    /// Está no cubículo: o buraco da parede fica ao alcance.
    #[serde(skip)]
    pub em_casa: bool,
}

impl Casaco {
    fn ocupado(&self, lugar: Lugar) -> u8 {
        // No buraco, o que é grande também ocupa.
        self.em(lugar).map(|p| if let Volume::Bolso(v) = volume(p.item) { v } else { 8 }).sum()
    }

    /// As peças que estão com ele agora: as do buraco só contam em casa.
    fn comigo(&self) -> impl Iterator<Item = &(Lugar, Peca)> {
        self.pecas.iter().filter(|(l, _)| self.em_casa || *l != Lugar::Buraco)
    }

    /// Fica só com o que passa no crivo; o buraco não é tocado.
    pub fn reter(&mut self, fica: impl Fn(Item) -> bool) {
        self.pecas.retain(|(l, p)| *l == Lugar::Buraco || fica(p.item));
        self.sobra.retain(|p| fica(p.item));
    }

    /// As peças de um lugar, da mais funda à de cima.
    pub fn em(&self, lugar: Lugar) -> impl Iterator<Item = &Peca> {
        self.pecas.iter().filter(move |(l, _)| *l == lugar).map(|(_, p)| p)
    }

    pub fn todas(&self) -> impl Iterator<Item = (Lugar, &Peca)> {
        self.pecas.iter().map(|(l, p)| (*l, p))
    }

    pub fn cabe(&self, item: Item, em: Lugar) -> bool {
        let vazio = self.em(em).next().is_none();
        match (em, volume(item)) {
            (Lugar::Buraco, v) => self.em_casa && self.ocupado(em) + if let Volume::Bolso(v) = v { v } else { 8 } <= em.cabe(),
            (Lugar::Esquerda, _) => vazio,
            (Lugar::Laco, Volume::Machado) => self.laco_costurado && vazio,
            (Lugar::Laco, _) | (_, Volume::Machado | Volume::Mao) => false,
            (Lugar::Dentro, _) if !chata(item) => false,
            (_, Volume::Bolso(v)) => self.ocupado(em) + v <= em.cabe(),
        }
    }

    /// Onde a mão guardaria isto sem pensar: o laço para o machado, o bolso de dentro para o que
    /// é chato, o bolso de fora com mais folga para o resto, e a mão esquerda por último.
    pub fn melhor_lugar(&self, item: Item) -> Option<Lugar> {
        let folga = |l: Lugar| l.cabe() - self.ocupado(l);
        let de_fora = if folga(Lugar::Esquerdo) > folga(Lugar::Direito) { [Lugar::Esquerdo, Lugar::Direito] } else { [Lugar::Direito, Lugar::Esquerdo] };
        [Lugar::Laco, Lugar::Dentro].into_iter().chain(de_fora).chain([Lugar::Esquerda]).find(|&l| self.cabe(item, l))
    }

    /// Guarda; devolve a peça se não couber.
    pub fn guardar(&mut self, peca: Peca, em: Lugar) -> Result<(), Peca> {
        if !self.cabe(peca.item, em) {
            return Err(peca);
        }
        self.pecas.push((em, peca));
        Ok(())
    }

    /// Tira a peça de cima de um lugar.
    pub fn tirar(&mut self, de: Lugar) -> Option<Peca> {
        let k = self.pecas.iter().rposition(|(l, _)| *l == de)?;
        Some(self.pecas.remove(k).1)
    }

    /// Tira uma peça desse tipo, de onde estiver mais à mão.
    pub fn tirar_um(&mut self, item: Item) -> Option<Peca> {
        let k = Lugar::TODOS.into_iter().filter(|l| *l != Lugar::Forro && (self.em_casa || *l != Lugar::Buraco)).find_map(|l| self.pecas.iter().rposition(|(onde, p)| *onde == l && p.item == item))?;
        Some(self.pecas.remove(k).1)
    }

    /// A história entrega uma peça e nunca falha: se não há lugar, ela fica em `sobra` até a mão
    /// direita pegá-la (e largar no chão o que levava).
    pub fn dar(&mut self, peca: impl Into<Peca>) {
        let peca = peca.into();
        match self.melhor_lugar(peca.item) {
            Some(lugar) => self.pecas.push((lugar, peca)),
            None => self.sobra.push(peca),
        }
    }

    pub fn quantos(&self, item: Item) -> usize {
        self.comigo().filter(|(_, p)| p.item == item).count() + self.sobra.iter().filter(|p| p.item == item).count()
    }

    pub fn tem(&self, item: Item) -> bool {
        self.quantos(item) > 0
    }

    /// Tira todas as peças desse tipo e diz quantas eram.
    pub fn esvaziar(&mut self, item: Item) -> usize {
        let antes = self.pecas.len() + self.sobra.len();
        let em_casa = self.em_casa;
        self.pecas.retain(|(l, p)| p.item != item || (*l == Lugar::Buraco && !em_casa));
        self.sobra.retain(|p| p.item != item);
        antes - self.pecas.len() - self.sobra.len()
    }

    /// De 0 a 1, o quanto os bolsos de fora fazem volume: o guarda repara acima de 0,8.
    pub fn volume_a_vista(&self) -> f32 {
        let cheio = |l: Lugar| self.ocupado(l) as f32 / l.cabe() as f32;
        cheio(Lugar::Direito).max(cheio(Lugar::Esquerdo))
    }

    /// O que a revista acha: tudo, menos o que está no forro.
    pub fn revista(&self) -> impl Iterator<Item = &Peca> {
        self.pecas.iter().filter(|(l, _)| l.revistado()).map(|(_, p)| p)
    }

    /// O que um batedor de carteira alcança: a peça de cima de um bolso de fora.
    pub fn furtavel(&mut self, direito: bool) -> Option<Peca> {
        self.tirar(if direito { Lugar::Direito } else { Lugar::Esquerdo })
    }

    /// A lista escrita, para quem liga a opção de vê-la sempre.
    pub fn lista(&self) -> Vec<String> {
        let mut nomes: Vec<&str> = self.pecas.iter().filter(|(l, _)| *l != Lugar::Buraco).map(|(_, p)| p.item.nome()).collect();
        nomes.sort_unstable();
        let mut lista: Vec<String> = Vec::new();
        for grupo in nomes.chunk_by(|a, b| a == b) {
            lista.push(if grupo.len() > 1 { format!("{} ({})", grupo[0], grupo.len()) } else { grupo[0].to_string() });
        }
        lista
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::mundo::mapa::Sorte;
    use bevy::utils::default;

    fn conta(casaco: &Casaco, mao: &Option<Peca>, chao: &[Peca]) -> usize {
        casaco.todas().count() + casaco.sobra.len() + usize::from(mao.is_some()) + chao.len()
    }

    #[test]
    fn nenhuma_sequencia_cria_ou_perde_peca() {
        let mut sorte = Sorte::nova(1865);
        let (mut casaco, mut mao, mut chao): (Casaco, Option<Peca>, Vec<Peca>) = (Casaco { laco_costurado: true, ..default() }, None, Vec::new());
        let mut entraram = 0;
        for passo in 0..10_000 {
            let lugar = Lugar::TODOS[sorte.ate(Lugar::TODOS.len())];
            match sorte.ate(5) {
                // Pega do mundo.
                0 if mao.is_none() => {
                    mao = Some(Item::TODOS[sorte.ate(Item::TODOS.len())].into());
                    entraram += 1;
                }
                // Guarda num lugar sorteado; se não couber, continua na mão.
                1 => mao = mao.take().and_then(|p| casaco.guardar(p, lugar).err()),
                2 if mao.is_none() => mao = casaco.tirar(lugar),
                // A história dá uma coisa.
                3 => {
                    casaco.dar(Item::TODOS[sorte.ate(Item::TODOS.len())]);
                    entraram += 1;
                    if let Some(sobrou) = casaco.sobra.pop() {
                        chao.extend(mao.replace(sobrou));
                    }
                }
                // Larga o que tem na mão.
                4 => chao.extend(mao.take()),
                _ => {}
            }
            assert_eq!(conta(&casaco, &mao, &chao), entraram, "no passo {passo}");
            for lugar in Lugar::TODOS {
                match lugar {
                    Lugar::Esquerda | Lugar::Laco => assert!(casaco.em(lugar).count() <= 1, "duas peças em {lugar:?} no passo {passo}"),
                    _ => assert!(casaco.ocupado(lugar) <= lugar.cabe(), "{lugar:?} estourou no passo {passo}"),
                }
                assert!(casaco.em(lugar).all(|p| p.item != Item::Machado) || matches!(lugar, Lugar::Laco | Lugar::Esquerda | Lugar::Buraco), "machado em {lugar:?}");
            }
            // Entra e sai de casa no meio do caminho: o buraco fecha e abre, e nada some.
            if passo % 97 == 0 {
                casaco.em_casa = !casaco.em_casa;
            }
        }
        assert!(entraram > 1000 && !chao.is_empty());
    }

    #[test]
    fn dar_funciona_com_tudo_cheio() {
        let mut casaco = Casaco::default();
        for _ in 0..40 {
            casaco.dar(Item::Garrafa);
        }
        // Duas nos bolsos de fora, uma na mão esquerda; as outras esperam a mão direita.
        assert_eq!((casaco.todas().count(), casaco.sobra.len(), casaco.quantos(Item::Garrafa)), (3, 37, 40));
        casaco.dar(Item::Relogio);
        assert_eq!(casaco.em(Lugar::Dentro).count(), 1, "o que é chato ainda entra no bolso de dentro");
    }

    #[test]
    fn o_machado_nunca_vai_para_um_bolso() {
        let mut casaco = Casaco::default();
        for lugar in [Lugar::Direito, Lugar::Esquerdo, Lugar::Dentro, Lugar::Forro, Lugar::Laco, Lugar::Buraco] {
            assert!(!casaco.cabe(Item::Machado, lugar), "{lugar:?} sem laço costurado");
        }
        assert_eq!(casaco.melhor_lugar(Item::Machado), Some(Lugar::Esquerda));
        casaco.laco_costurado = true;
        assert_eq!(casaco.melhor_lugar(Item::Machado), Some(Lugar::Laco));
        casaco.dar(Item::Machado);
        assert!(!casaco.cabe(Item::Machado, Lugar::Laco), "um machado só");
        assert!(!casaco.cabe(Item::Maca, Lugar::Laco) && !casaco.cabe(Item::Repolho, Lugar::Direito) && !casaco.cabe(Item::Pao, Lugar::Dentro));
    }

    #[test]
    fn a_falta_de_espaco_obriga_a_escolher() {
        let mut casaco = Casaco::default();
        casaco.dar(Item::Pao);
        casaco.dar(Item::Pao);
        // Um pão em cada bolso: a garrafa já não entra em nenhum.
        assert_eq!(casaco.melhor_lugar(Item::Garrafa), Some(Lugar::Esquerda));
        assert_eq!(casaco.melhor_lugar(Item::Maca), Some(Lugar::Direito));
        assert_eq!(casaco.tirar_um(Item::Pao).map(|p| p.item), Some(Item::Pao));
        assert_eq!((casaco.quantos(Item::Pao), casaco.esvaziar(Item::Pao), casaco.tem(Item::Pao)), (1, 1, false));
        assert!(casaco.volume_a_vista() < 0.01);
    }

    #[test]
    fn a_revista_nao_acha_o_forro_e_o_casaco_volta_igual_do_arquivo() {
        let mut casaco = Casaco { laco_costurado: true, ..default() };
        casaco.dar(Peca { item: Item::Machado, marcas: Marcas { sangue: true, ..default() } });
        casaco.guardar(Item::Relogio.into(), Lugar::Forro).unwrap();
        casaco.dar(Item::Pao);
        casaco.dar(Item::Lebre);
        assert!(casaco.revista().all(|p| p.item != Item::Relogio) && casaco.revista().count() == 3);
        let escrito = ron::to_string(&casaco).unwrap();
        let lido: Casaco = ron::from_str(&escrito).unwrap();
        assert_eq!(lido, casaco);
        assert_eq!(lido.lista(), ["a lebre", "o machado", "o pão", "o relógio"]);
    }

    #[test]
    fn o_buraco_so_existe_em_casa_e_a_mao_acha_cada_lugar() {
        let mut casaco = Casaco { em_casa: true, ..default() };
        casaco.guardar(Item::Machado.into(), Lugar::Buraco).unwrap();
        casaco.guardar(Item::Pao.into(), Lugar::Buraco).unwrap();
        assert!(casaco.tem(Item::Pao));
        casaco.em_casa = false;
        assert!(!casaco.tem(Item::Pao) && casaco.tirar_um(Item::Pao).is_none() && !casaco.cabe(Item::Maca, Lugar::Buraco));
        assert_eq!((casaco.esvaziar(Item::Pao), casaco.revista().count(), casaco.lista().len()), (0, 0, 0));
        casaco.reter(|_| false);
        casaco.em_casa = true;
        assert_eq!(casaco.quantos(Item::Pao) + casaco.quantos(Item::Machado), 2, "o que ficou em casa continua lá");
        for lugar in Lugar::TODOS {
            assert_eq!(Lugar::apontado(lugar.ancora(), true), lugar);
        }
        assert_ne!(Lugar::apontado(Lugar::Buraco.ancora(), false), Lugar::Buraco);
    }
}
