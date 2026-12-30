//! Conversa de verdade com quem passa. O jogador escolhe o que dizer: pergunta o caminho
//! (e a pessoa aponta), puxa assunto, pede, oferece o que tem na mão, provoca. Sem conversa
//! aberta, as mãos fazem o resto: empurram quem está na frente e entram no bolso de quem
//! está de costas.

use bevy::{ecs::system::SystemParam, prelude::*};

use crate::{
    jogo::briga::Briga,
    jogo::furto::MaoAlheia,
    interface::carta::Carta,
    interface::entrada::{Acao, Intencao, LerEntrada, Navegacao, menu_escrito},
    jogo::eu::{Gesto, Item, Maos},
    jogo::eventos::Historia,
    povo::falas::Falas,
    povo::gente::Tipo,
    jogo::jogador::Jogador,
    mundo::mapa::{Mapa, Sorte},
    povo::memoria::{Atitude, Boatos, Contos, Feito, Lembranca},
    povo::multidao::{Estado, MERCADORIAS, Pessoa},
    atmosfera::luz::Relogio,
    jogo::vida::{ALTURA_DA_BOCA, Dicas, dinheiro, Fala, Fase, Fim, Flagrante, Som, Vida, Voz},
};

/// Como o jogador aparece nas legendas.
const EU: &str = "Você";
/// Até onde a conversa aguenta antes de se desfazer.
const DISTANCIA: f32 = 3.8;

#[derive(Clone, PartialEq, Debug)]
pub enum Opcao {
    /// Nome do destino e onde fica.
    Caminho(String, Vec2),
    Aqui,
    Prosa,
    Rumor,
    /// Índice em `MERCADORIAS`, e o preço que esta pessoa faz a ele.
    Comprar(usize, i32),
    Desculpas,
    Esmola,
    Oferecer(Item),
    Pedir,
    Provocar,
    Adeus,
}

impl Opcao {
    fn rotulo(&self) -> String {
        match self {
            Self::Caminho(nome, _) => format!("Perguntar o caminho ({nome})"),
            Self::Aqui => "Perguntar que lugar é este".into(),
            Self::Prosa => "Puxar conversa".into(),
            Self::Rumor => "Perguntar o que se conta por aí".into(),
            Self::Comprar(k, preco) => format!("{} ({})", MERCADORIAS[*k].0, dinheiro(*preco)),
            Self::Desculpas => "Pedir desculpas".into(),
            Self::Esmola => "Dar um copeque".into(),
            Self::Oferecer(item) => format!("Oferecer {}", item.nome()),
            Self::Pedir => "Pedir um copeque".into(),
            Self::Provocar => "Provocar".into(),
            Self::Adeus => "Deixar para lá".into(),
        }
    }
}

#[derive(Resource, Default)]
pub struct Conversa {
    pub com: Option<Entity>,
    titulo: String,
    opcoes: Vec<Opcao>,
    cursor: usize,
    /// O que o jogador apertou com o menu aberto, guardado antes que o resto do jogo veja.
    entrada: Navegacao,
    /// Falas marcadas para daqui a pouco: a resposta vem depois da pergunta.
    fila: Vec<(f32, Fala)>,
    /// Quantos assuntos já se puxou nesta conversa.
    assunto: usize,
    /// Empurrão marcado: em quem, e quando as mãos chegam.
    tranco: Option<(Entity, f32)>,
}

impl Conversa {
    pub fn abrir(&mut self, com: Entity) {
        (self.com, self.cursor, self.assunto, self.entrada) = (Some(com), 0, 0, Navegacao::default());
        self.opcoes.clear();
    }

    fn fechar(&mut self) {
        self.com = None;
        self.opcoes.clear();
    }

    pub fn aberta(&self) -> bool {
        self.com.is_some()
    }

    /// A história tomou a palavra: a conversa de rua acaba ali.
    pub fn encerrar(&mut self) {
        if self.com.is_some() {
            self.fechar();
        }
    }

    /// O menu como o HUD o escreve: quem é, e as respostas numeradas.
    pub fn texto(&self) -> String {
        if self.com.is_none() || self.opcoes.is_empty() {
            return String::new();
        }
        menu_escrito(&self.titulo, self.cursor, self.opcoes.iter().map(Opcao::rotulo))
    }
}

#[derive(SystemParam)]
struct Recados<'w> {
    sons: MessageWriter<'w, Som>,
    falar: MessageWriter<'w, Fala>,
    flagrantes: MessageWriter<'w, Flagrante>,
    notas: MessageWriter<'w, crate::diario::Nota>,
    impactos: MessageWriter<'w, crate::jogo::impacto::Impacto>,
    lembrancas: MessageWriter<'w, Lembranca>,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Conversa>()
        .add_systems(Update, capturar.after(LerEntrada).before(Fase::Historia))
        .add_systems(Update, (conduzir, abordar, crate::jogo::furto::conduzir).chain().in_set(Fase::Gente).after(crate::povo::multidao::contato));
}

/// Com o menu aberto, os botões são da conversa: nada mais no jogo os vê.
fn capturar(mut conversa: ResMut<Conversa>, mut intencao: ResMut<Intencao>) {
    if conversa.com.is_none() {
        return;
    }
    conversa.entrada = intencao.tomar_menu();
}

/// As respostas possíveis a esta pessoa, agora.
fn respostas(p: &Pessoa, vida: &Vida, maos: &Maos, destino: Option<(String, Vec2)>) -> Vec<Opcao> {
    // Tem do que se desculpar com quem guarda dele um empurrão, um insulto, um furto.
    let deve = p.memoria.fatos.iter().any(|f| matches!(f.oque, Feito::Empurrou | Feito::Provocou | Feito::Furtou | Feito::Encarou | Feito::Ameacou | Feito::Bateu));
    let desculpas = deve.then_some(Opcao::Desculpas);
    // Quem tem medo ou raiva dele não conversa: ou ouve as desculpas, ou nada.
    match p.atitude {
        Atitude::ComMedo => return desculpas.into_iter().chain([Opcao::Adeus]).collect(),
        Atitude::Hostil => return desculpas.into_iter().chain([Opcao::Provocar, Opcao::Adeus]).collect(),
        _ => {}
    }
    let mut opcoes = vec![destino.map_or(Opcao::Aqui, |(nome, onde)| Opcao::Caminho(nome, onde)), Opcao::Prosa, Opcao::Rumor];
    if p.base == Estado::Posto {
        let k = p.de as usize % MERCADORIAS.len();
        // Quem desconfia cobra um copeque a mais.
        opcoes.push(Opcao::Comprar(k, MERCADORIAS[k].1 + i32::from(p.atitude == Atitude::Desconfiada)));
    }
    opcoes.extend(desculpas);
    match maos.segura {
        Some(item) => opcoes.push(Opcao::Oferecer(item)),
        None if p.tipo == Tipo::Velho => opcoes.push(Opcao::Esmola),
        None if vida.copeques < 20 && !p.limpo => opcoes.push(Opcao::Pedir),
        None => {}
    }
    opcoes.extend([Opcao::Provocar, Opcao::Adeus]);
    opcoes
}

/// Passos de gente, arredondados como quem responde de cabeça.
fn em_passos(metros: f32) -> u32 {
    let passos = metros / 0.75;
    let grao = if passos > 400.0 { 100.0 } else if passos > 120.0 { 50.0 } else { 10.0 };
    ((passos / grao).round() * grao).max(grao) as u32
}

/// Quanto demora a resposta: o tempo de ouvir a pergunta.
fn pausa(pergunta: &str) -> f32 {
    (1.1 + pergunta.chars().count() as f32 * 0.035).min(3.2)
}

fn conduzir(
    tempo: Res<Time>,
    falas: Res<Falas>,
    mapa: Res<Mapa>,
    carta: Res<Carta>,
    fim: Res<Fim>,
    historia: Res<Historia>,
    (boatos, contos, relogio): (Res<Boatos>, Res<Contos>, Res<Relogio>),
    mut vida: ResMut<Vida>,
    mut maos: ResMut<Maos>,
    mut conversa: ResMut<Conversa>,
    mut briga: ResMut<Briga>,
    jogador: Single<&Transform, With<Jogador>>,
    mut gente: Query<(&mut Pessoa, &Transform), Without<Jogador>>,
    mut recados: Recados,
    mut sorte: Local<Option<Sorte>>,
) {
    let Recados { sons, falar, flagrantes, lembrancas, .. } = &mut recados;
    let agora = tempo.elapsed_secs();
    let sorte = sorte.get_or_insert_with(|| Sorte::nova(1865));
    let conversa = &mut *conversa;
    // As respostas marcadas chegam na sua hora.
    conversa.fila.retain(|(quando, fala)| {
        if agora >= *quando {
            falar.write(fala.clone());
        }
        agora < *quando
    });
    let Some(com) = conversa.com else { return };
    let aqui3 = jogador.translation;
    let aqui = aqui3.xz();
    let Ok((mut p, t)) = gente.get_mut(com) else {
        conversa.fechar();
        return;
    };
    let pos = t.translation.xz();
    if fim.0.is_some() || p.recolhido || pos.distance(aqui) > DISTANCIA || matches!(p.estado, Estado::Cambaleando | Estado::Fugindo | Estado::Advertindo | Estado::Brigando) {
        conversa.fechar();
        return;
    }
    // Enquanto se fala, a pessoa fica: virada para o jogador, sem pressa de ir embora.
    if p.estado == Estado::Atendendo {
        (p.ate, p.foco) = (p.ate.max(agora + 1.2), aqui);
    } else {
        p.reagir(Estado::Atendendo, agora + 1.2, aqui);
    }

    let destino = historia.destino.or(carta.destino.map(|d| mapa.lugares[d].vista)).filter(|d| d.distance(aqui) > 30.0).map(|onde| {
        let perto = mapa.lugares.iter().map(|l| (l.vista.distance(onde).min(l.alvo.distance(onde)), l)).min_by(|a, b| a.0.total_cmp(&b.0));
        (perto.filter(|(d, _)| *d < 80.0).map_or("o lugar que procuro".to_string(), |(_, l)| l.nome.clone()), onde)
    });
    conversa.titulo = format!("Com {}", p.tipo.com_artigo());
    conversa.opcoes = respostas(&p, &vida, &maos, destino);
    let n = conversa.opcoes.len();
    let entrada = std::mem::take(&mut conversa.entrada);
    conversa.cursor = entrada.mover(conversa.cursor, n);
    if entrada.voltar {
        conversa.fechar();
        return;
    }
    let Some(escolhida) = entrada.decidido(conversa.cursor, n) else { return };
    conversa.cursor = escolhida;
    let opcao = conversa.opcoes[escolhida].clone();

    let cabeca = t.translation + Vec3::Y * ALTURA_DA_BOCA;
    let (quem, voz, pes) = (p.tipo.nome(), p.voz, t.translation);
    let dela = |texto: &str| Fala::de_pe(quem, voz, pes, texto);
    let minha = |texto: &str| Fala { quem: EU, texto: texto.into(), em: aqui3, voz: Voz::Homem(2), direta: true };
    // Pergunta agora, resposta depois de ouvida.
    let mut trocar = |conversa: &mut Conversa, p: &mut Pessoa, pergunta: &str, resposta: &str| {
        let espera = pausa(pergunta);
        falar.write(minha(pergunta));
        conversa.fila.push((agora + espera, dela(resposta)));
        p.gesto = agora + espera + 2.6;
        p.ate = p.ate.max(agora + espera + 3.5);
        espera
    };
    match opcao {
        Opcao::Caminho(nome, onde) => {
            let pergunta = format!("Com licença. Procuro um endereço: {nome}. Para que lado fica?");
            let ate = onde - pos;
            // Nem todo mundo conhece a cidade: quem chegou ontem não sabe.
            if p.figura % 7 == 0 {
                trocar(conversa, &mut p, &pergunta, Falas::uma(&falas.sem_rumo, sorte));
            } else {
                let resposta = if ate.length() < 70.0 { Falas::uma(&falas.caminho_perto, sorte).to_string() } else { Falas::uma(&falas.caminho, sorte).replace("{passos}", &em_passos(ate.length()).to_string()) };
                let espera = trocar(conversa, &mut p, &pergunta, &resposta);
                p.aponta = Some((ate.normalize_or(Vec2::X), agora + espera, agora + espera + 3.4));
            }
        }
        Opcao::Aqui => {
            let perto = mapa.lugares.iter().map(|l| (l.vista.distance(aqui), l)).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|(d, _)| *d < 160.0);
            let resposta = match perto {
                Some((_, lugar)) => Falas::uma(&falas.aqui, sorte).replace("{lugar}", &lugar.nome),
                None => Falas::uma(&falas.aqui_nenhum, sorte).to_string(),
            };
            trocar(conversa, &mut p, "Desculpe. Que lugar é este?", &resposta);
        }
        // Quem está de pé atrás com ele responde curto.
        Opcao::Prosa if p.atitude >= Atitude::Reservada => {
            let assuntos = &falas.prosa[&p.tipo];
            let pergunta = &assuntos[(p.figura as usize + conversa.assunto) % assuntos.len()].0;
            trocar(conversa, &mut p, pergunta, Falas::uma(&falas.frio, sorte));
            conversa.assunto += 1;
        }
        Opcao::Prosa => {
            let assuntos = &falas.prosa[&p.tipo];
            let (pergunta, resposta) = &assuntos[(p.figura as usize + conversa.assunto) % assuntos.len()];
            trocar(conversa, &mut p, pergunta, resposta);
            // Falar com gente faz bem a quem só fala sozinho, mas só as primeiras vezes.
            if conversa.assunto < 2 {
                vida.pesar(0.4);
            }
            conversa.assunto += 1;
        }
        Opcao::Rumor => {
            // O que ela conta é o que ouviu de verdade: às vezes, o que ele mesmo fez.
            let resposta = if p.tipo == Tipo::Guarda && vida.calor > 30.0 {
                Falas::uma(&falas.desconfia, sorte)
            } else if p.atitude == Atitude::Amiga && vida.calor > 30.0 {
                Falas::uma(&falas.aviso_guarda, sorte)
            } else if let Some((_, boato)) = boatos.para_contar(p.memoria.ouviu) {
                contos.de(boato, relogio.dia)
            } else {
                Falas::uma(&falas.rumores, sorte)
            };
            trocar(conversa, &mut p, "O que se conta por aí?", resposta);
        }
        Opcao::Comprar(k, preco) => {
            let tabela = MERCADORIAS[k].1;
            // Quem gosta dele fia uma vez; os outros querem ver o dinheiro.
            let fiado = vida.copeques < preco && p.atitude == Atitude::Amiga && !p.limpo;
            let texto = if fiado || vida.pagar(preco) {
                match tabela {
                    2 => vida.casaco.dar(Item::Pao),
                    1 => vida.fome = (vida.fome - 12.0).max(0.0),
                    _ => vida.casaco.dar(Item::Laco),
                }
                sons.write(Som::aqui(if tabela == 1 { "gole" } else { "moedas" }, 0.7));
                maos.gesticular(Gesto::Oferecer, agora);
                if fiado {
                    p.limpo = true;
                    Falas::uma(&falas.fia, sorte)
                } else {
                    lembrancas.write(Lembranca { quem: com, feito: Feito::Comprou });
                    Falas::uma(if preco > tabela { &falas.caro } else { &falas.venda }, sorte)
                }
            } else {
                Falas::uma(&falas.fiado, sorte)
            };
            falar.write(dela(texto));
            p.gesto = agora + 2.6;
        }
        Opcao::Desculpas => {
            maos.gesticular(Gesto::Oferecer, agora);
            // Uma vez por dia, e só o que tem perdão: quem apanhou ou viu o machado não quer ouvir.
            let ja_pediu = p.memoria.fatos.iter().any(|f| f.oque == Feito::Desculpou && f.dia as u32 == relogio.dia);
            let grave = p.memoria.fatos.iter().any(|f| f.oque.violento());
            let aceita = !ja_pediu && !grave;
            let resposta = Falas::uma(if aceita { &falas.desculpa_aceita } else { &falas.desculpa_recusa }, sorte);
            trocar(conversa, &mut p, Falas::uma(&falas.desculpa, sorte), resposta);
            if aceita {
                lembrancas.write(Lembranca { quem: com, feito: Feito::Desculpou });
                // Pedir perdão a um estranho custa ao orgulho e alivia a alma.
                vida.pesar(0.6);
            }
            conversa.fechar();
        }
        Opcao::Esmola => {
            let texto = if vida.copeques < 1 {
                Falas::uma(&falas.sem_esmola, sorte)
            } else {
                vida.copeques -= 1;
                maos.gesticular(Gesto::Oferecer, agora);
                sons.write(Som::aqui("moedas", 0.5));
                lembrancas.write(Lembranca { quem: com, feito: Feito::Esmola });
                if vida.esmolas < 6 {
                    vida.esmolas += 1;
                    vida.pesar(1.5);
                }
                Falas::uma(&falas.esmola, sorte)
            };
            falar.write(dela(texto));
            p.gesto = agora + 2.6;
        }
        Opcao::Oferecer(item) => {
            maos.gesticular(Gesto::Oferecer, agora);
            let pobre = matches!(p.tipo, Tipo::Velho | Tipo::Menino | Tipo::Mulher | Tipo::Operario);
            let serve = item.sustento().is_some() || matches!(item, Item::Repolho | Item::Moeda);
            let texto = if item == Item::Machado {
                p.reagir(Estado::Fugindo, agora + 4.0, aqui);
                sons.write(Som::em(if p.tipo.mulher() { "ai_m" } else { "ai_h" }, cabeca, 1.0));
                flagrantes.write(Flagrante { em: aqui, gravidade: 8.0 });
                lembrancas.write(Lembranca { quem: com, feito: Feito::Ameacou });
                conversa.fechar();
                Falas::uma(&falas.socorro, sorte)
            } else if pobre && serve {
                maos.segura = None;
                lembrancas.write(Lembranca { quem: com, feito: Feito::Esmola });
                vida.pesar(if matches!(p.tipo, Tipo::Velho | Tipo::Menino) { 2.0 } else { 0.8 });
                Falas::uma(&falas.aceita, sorte)
            } else {
                Falas::uma(&falas.recusa, sorte)
            };
            falar.write(dela(texto));
            p.gesto = agora + 2.6;
        }
        Opcao::Pedir => {
            let chance = match p.tipo {
                Tipo::Senhora => 45,
                Tipo::Estudante => 32,
                Tipo::Mercador => 25,
                Tipo::Operario | Tipo::Mulher => 20,
                Tipo::Velho => 5,
                Tipo::Menino | Tipo::Guarda => 0,
            };
            p.limpo = true;
            maos.gesticular(Gesto::Oferecer, agora);
            // Pedir custa: é a primeira coisa que o orgulho dele não perdoa.
            vida.pesar(-0.8);
            let deu = sorte.ate(100) < chance;
            let resposta = if deu { Falas::uma(&falas.pedir_sim, sorte) } else { Falas::uma(&falas.pedir_nao, sorte) };
            let pergunta = Falas::uma(&falas.pedir, sorte);
            trocar(conversa, &mut p, pergunta, resposta);
            if deu {
                vida.copeques += 1 + sorte.ate(3) as i32;
                sons.write(Som::aqui("moedas", 0.5));
            } else if p.tipo == Tipo::Guarda {
                vida.calor = (vida.calor + 3.0).min(100.0);
            }
        }
        Opcao::Provocar => {
            let insulto = Falas::uma(&falas.insultos, sorte);
            let revide = Falas::uma(&falas.provocado[&p.tipo], sorte);
            let espera = trocar(conversa, &mut p, insulto, revide);
            lembrancas.write(Lembranca { quem: com, feito: Feito::Provocou });
            match p.tipo {
                // O operário não leva desaforo: parte para cima (`briga.rs`).
                Tipo::Operario => {
                    briga.ofender(com);
                    sons.write(Som::em("grito_h", cabeca, 1.0));
                }
                Tipo::Guarda => {
                    vida.advertencias += 1;
                    vida.calor = (vida.calor + 10.0).min(100.0);
                }
                Tipo::Mulher | Tipo::Menino => {
                    p.depois = Estado::Fugindo;
                    p.ate = agora + espera + 1.2;
                }
                Tipo::Mercador | Tipo::Senhora => {
                    flagrantes.write(Flagrante { em: aqui, gravidade: 8.0 });
                }
                Tipo::Velho => vida.pesar(-2.0),
                Tipo::Estudante => briga.ofender(com),
            }
            conversa.fechar();
        }
        Opcao::Adeus => {
            if sorte.ate(100) < 60 {
                falar.write(dela(Falas::uma(&falas.despedida, sorte)));
            }
            p.ate = agora + 1.0;
            conversa.fechar();
        }
    }
}

/// Sem conversa aberta: as mãos empurram quem está na frente e tentam o bolso de quem está de costas.
fn abordar(
    tempo: Res<Time>,
    falas: Res<Falas>,
    fim: Res<Fim>,
    mut intencao: ResMut<Intencao>,
    mut dicas: ResMut<Dicas>,
    mut vida: ResMut<Vida>,
    mut maos: ResMut<Maos>,
    mut conversa: ResMut<Conversa>,
    jogador: Single<&Transform, With<Jogador>>,
    mut gente: Query<(Entity, &mut Pessoa, &Transform), Without<Jogador>>,
    mut mao: ResMut<MaoAlheia>,
    (mut briga, mut historia): (ResMut<Briga>, ResMut<Historia>),
    mut recados: Recados,
    mut sorte: Local<Option<Sorte>>,
) {
    let Recados { sons, falar, flagrantes, impactos, notas, lembrancas, .. } = &mut recados;
    let agora = tempo.elapsed_secs();
    let sorte = sorte.get_or_insert_with(|| Sorte::nova(vida.vida_numero as u64 * 131 + 3));
    let aqui = jogador.translation.xz();
    let frente = jogador.forward().xz().normalize_or(Vec2::NEG_Y);

    // As mãos chegaram: o empurrão acontece.
    if let Some((alvo, _)) = conversa.tranco.filter(|&(_, quando)| agora >= quando) {
        conversa.tranco = None;
        if let Ok((_, mut p, t)) = gente.get_mut(alvo) {
            let perto = t.translation.xz().distance(aqui) < 2.0 && p.estado != Estado::Cambaleando;
            if perto && !crate::jogo::briga::mao_desce(p.tipo) {
                // Contra criança a mão não desce: as mãos chegam e param.
                maos.parar();
                historia.pensamentos.push_back("Não.".into());
            } else if perto && intencao.segurando(Acao::Empurrar) && t.translation.xz().distance(aqui) < 1.15 {
                // Quem segura o botão não empurra: agarra pelo casaco.
                briga.agarra = Some(alvo);
                p.calado = agora + 1.5;
                sons.write(Som::aqui("pano", 0.6));
                falar.write(p.diz(t.translation, Falas::uma(&falas.agarrado, sorte)));
                lembrancas.write(Lembranca { quem: alvo, feito: Feito::Empurrou });
                flagrantes.write(Flagrante { em: aqui, gravidade: 6.0 });
            } else if perto {
                briga.ofender(alvo);
                p.calado = agora + 2.0;
                p.derrubar(frente * 3.8, agora, 0.9, aqui);
                lembrancas.write(Lembranca { quem: alvo, feito: Feito::Empurrou });
                // Quem empurra também sente: mais num homem feito, menos numa criança.
                let peso = match p.tipo {
                    Tipo::Menino => 0.45,
                    Tipo::Mulher | Tipo::Velho | Tipo::Senhora | Tipo::Estudante => 0.65,
                    _ => 0.85,
                };
                impactos.write(crate::jogo::impacto::Impacto::novo(crate::jogo::impacto::Contato::Pancada, Vec3::NEG_Z, peso).com_pausa());
                sons.write(Som::aqui("pano", 0.5));
                sons.write(Som::em(p.tipo.grito(), t.translation + Vec3::Y * ALTURA_DA_BOCA, 1.0));
                falar.write(p.diz(t.translation, Falas::uma(&falas.empurrao[&p.tipo], sorte)));
                match p.tipo {
                    Tipo::Mulher | Tipo::Menino => p.depois = Estado::Fugindo,
                    Tipo::Velho => vida.pesar(-3.0),
                    Tipo::Guarda => {
                        vida.advertencias += 1;
                        vida.calor = (vida.calor + 15.0).min(100.0);
                    }
                    _ => {}
                }
                flagrantes.write(Flagrante { em: aqui, gravidade: if matches!(p.tipo, Tipo::Mercador | Tipo::Senhora) { 12.0 } else { 6.0 } });
            }
        }
    }
    if fim.0.is_some() || conversa.aberta() || maos.ocupadas(agora) || mao.ocupada() || briga.agarra.is_some() || briga.caido() {
        return;
    }
    // Quem está ao alcance dos braços.
    let perto = gente
        .iter()
        .filter(|(_, p, _)| !p.recolhido && p.estado != Estado::Cambaleando)
        .map(|(e, p, t)| (t.translation.xz() - aqui, e, p, t))
        .filter(|(ate, ..)| ate.length() < 1.6 && ate.normalize_or_zero().dot(frente) > 0.6)
        .min_by(|a, b| a.0.length().total_cmp(&b.0.length()));
    let Some((ate, alvo, p, t)) = perto else { return };
    if dicas.mao.is_none() {
        dicas.mao = Some(format!("[{}]  Empurrar", intencao.rotulo(Acao::Empurrar)));
    }
    if intencao.empurrar {
        intencao.empurrar = false;
        maos.gesticular(Gesto::Empurrar, agora);
        notas.write(crate::diario::Nota::Agiu("empurrou"));
        conversa.tranco = Some((alvo, agora + crate::jogo::briga::Golpe::Empurrao.tempos().preparo));
        return;
    }
    // De costas, distraído, de bolso ao alcance.
    let de_costas = t.forward().xz().normalize_or_zero().dot(ate.normalize_or_zero()) > 0.45;
    let distraido = matches!(p.estado, Estado::Andando | Estado::Roda | Estado::Posto);
    if de_costas && distraido && !p.limpo && ate.length() < 1.3 && maos.segura.is_none() && dicas.q.is_none() {
        dicas.q = Some("Segurar: a mão no bolso".into());
        if intencao.alternativa {
            intencao.alternativa = false;
            notas.write(crate::diario::Nota::Agiu("pôs a mão no bolso"));
            mao.comecar(alvo, p, t.translation.xz(), t.forward().xz().normalize_or_zero() * p.passo);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn os_passos_saem_redondos() {
        assert_eq!(em_passos(30.0), 40);
        assert_eq!(em_passos(200.0), 250);
        assert_eq!(em_passos(900.0), 1200);
        assert_eq!(em_passos(1.0), 10, "nunca zero passos");
    }

    #[test]
    fn a_resposta_espera_a_pergunta_acabar() {
        assert!(pausa("Oi.") < pausa("Com licença. Procuro um endereço: a casa da velha. Para que lado fica?"));
        assert!(pausa(&"a".repeat(400)) <= 3.2);
    }

    #[test]
    fn o_que_se_pode_dizer_depende_do_que_a_pessoa_sabe() {
        let (vida, maos) = (Vida::default(), Maos::default());
        let mut feirante = Pessoa::de_teste(1);
        (feirante.estado, feirante.base) = (Estado::Posto, Estado::Posto);
        let k = feirante.de as usize % MERCADORIAS.len();
        let tabela = MERCADORIAS[k].1;
        // Com quem não sabe nada dele: a conversa de sempre, pelo preço de sempre, sem desculpas a pedir.
        let neutras = respostas(&feirante, &vida, &maos, None);
        assert!(neutras.contains(&Opcao::Comprar(k, tabela)) && neutras.contains(&Opcao::Prosa) && !neutras.contains(&Opcao::Desculpas));
        // Empurrado: aparece o pedido de desculpas.
        feirante.memoria.lembrar(Feito::Empurrou, 1);
        assert!(respostas(&feirante, &vida, &maos, None).contains(&Opcao::Desculpas));
        // Quem desconfia cobra um copeque a mais.
        feirante.atitude = Atitude::Desconfiada;
        assert!(respostas(&feirante, &vida, &maos, None).contains(&Opcao::Comprar(k, tabela + 1)));
        // Quem tem raiva não vende nem conversa; quem tem medo, nem briga.
        feirante.atitude = Atitude::Hostil;
        assert_eq!(respostas(&feirante, &vida, &maos, None), [Opcao::Desculpas, Opcao::Provocar, Opcao::Adeus]);
        feirante.atitude = Atitude::ComMedo;
        assert_eq!(respostas(&feirante, &vida, &maos, None), [Opcao::Desculpas, Opcao::Adeus]);
        // E quem só ouviu contar, sem ter vivido nada com ele, não tem do que ser desculpado.
        let mut outro = Pessoa::de_teste(2);
        outro.atitude = Atitude::ComMedo;
        assert_eq!(respostas(&outro, &vida, &maos, None), [Opcao::Adeus]);
    }

    #[test]
    fn o_menu_marca_a_resposta_escolhida() {
        let mut conversa = Conversa::default();
        assert!(conversa.texto().is_empty());
        conversa.abrir(Entity::from_raw_u32(7).unwrap());
        conversa.titulo = "Com o velho".into();
        conversa.opcoes = vec![Opcao::Aqui, Opcao::Prosa, Opcao::Adeus];
        conversa.cursor = 1;
        let texto = conversa.texto();
        let linhas: Vec<&str> = texto.lines().collect();
        assert_eq!(linhas.len(), 4);
        assert!(linhas[2].starts_with('›') && linhas[2].contains("2  Puxar conversa"), "{}", linhas[2]);
        assert!(!linhas[1].starts_with('›'));
    }
}
