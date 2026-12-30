//! O estado de Raskólnikov e o que a cidade oferece a ele. Não há barra de vida:
//! quem mede o jogo é a consciência, e o corpo (fome, sono, vodca) pesa sobre ela.

use bevy::{prelude::*, render::view::ColorGrading};

use crate::{
    interface::entrada::Intencao,
    jogo::eventos::Historia,
    jogo::jogador::{Jogador, MoverJogador},
    atmosfera::luz::{Atmosfera, Relogio},
    mundo::mapa::{Mapa, Sorte},
};

/// Ordem em que o botão de interagir é disputado: a história primeiro, os bichos por último.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum Fase {
    Historia,
    /// O que está ao alcance da mão.
    Coisas,
    Lugares,
    Gente,
    Bichos,
}

/// O que cada botão faria agora. Quem preenche primeiro fica com o botão.
#[derive(Resource, Default)]
pub struct Dicas {
    pub e: Option<String>,
    pub q: Option<String>,
    /// O que se leva na mão e o que dá para fazer com isso.
    pub mao: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Voz {
    Homem(u8),
    Mulher(u8),
    Crianca,
    Velho,
}

/// Alguém disse algo. `direta` é resposta ao jogador e passa na frente do falatório.
#[derive(Message, Clone)]
pub struct Fala {
    pub quem: &'static str,
    pub texto: String,
    pub em: Vec3,
    pub voz: Voz,
    pub direta: bool,
}

/// A altura da boca de quem está de pé: é de lá que a fala sai.
pub const ALTURA_DA_BOCA: f32 = 1.6;

impl Fala {
    /// O que alguém de pé em `pes` diz ao jogador.
    pub fn de_pe(quem: &'static str, voz: Voz, pes: Vec3, texto: impl Into<String>) -> Self {
        Self { quem, texto: texto.into(), em: pes + Vec3::Y * ALTURA_DA_BOCA, voz, direta: true }
    }
}

/// Pedido de som. Sem posição, toca "na cabeça" do jogador.
#[derive(Message, Clone)]
pub struct Som {
    pub nome: String,
    pub em: Option<Vec3>,
    pub volume: f32,
}

impl Som {
    pub fn aqui(nome: &str, volume: f32) -> Self {
        Self { nome: nome.into(), em: None, volume }
    }

    pub fn em(nome: &str, em: Vec3, volume: f32) -> Self {
        Self { nome: nome.into(), em: Some(em), volume }
    }
}

/// Barulho ou violência num ponto: bichos e gente por perto se assustam.
#[derive(Message, Clone, Copy)]
pub struct Susto {
    pub em: Vec3,
    pub raio: f32,
}

/// Comida no chão: pombos e cães vêm atrás.
#[derive(Message, Clone, Copy)]
pub struct Isca(pub Vec3);

/// Um bicho comeu o que estava no chão neste ponto.
#[derive(Message, Clone, Copy)]
pub struct Comeu(pub Vec3);

/// Delito à vista de quem está na rua: as testemunhas contam para a polícia.
#[derive(Message, Clone, Copy)]
pub struct Flagrante {
    pub em: Vec2,
    pub gravidade: f32,
}

/// Tranco no jogador: o revide de quem foi empurrado.
#[derive(Message)]
pub struct Empurrao(pub Vec2);

/// Leva o jogador a um ponto do mapa (coche, recomeço).
#[derive(Message)]
pub struct Viagem {
    pub para: Vec2,
    pub olhar: Vec2,
}

/// Fim de uma vida. O texto diz como acabou.
#[derive(Resource, Default)]
pub struct Fim(pub Option<String>);

#[derive(Resource, Clone)]
pub struct Vida {
    /// 0 a 100. Em zero, o delírio vence.
    pub consciencia: f32,
    /// 0 saciado, 100 morrendo de fome.
    pub fome: f32,
    pub sono: f32,
    pub embriaguez: f32,
    /// Atenção da polícia.
    pub calor: f32,
    pub copeques: i32,
    pub relogio_do_pai: bool,
    pub paes: u32,
    pub lebres: u32,
    pub peixes: u32,
    pub lacos: u32,
    /// Laços armados: lugar e hora em que foram postos.
    pub armados: Vec<(String, f32)>,
    pub advertencias: u32,
    pub esmolas: u32,
    rezas: u32,
    velas: u32,
    ressaca: f32,
    /// Horas dormidas ainda não descontadas do corpo.
    dormiu: f32,
    /// Roupa molhada de chuva: 0 seca, 100 encharcada.
    pub molhado: f32,
    /// Graus à sombra na rua, pelo último tempo que fez.
    pub graus: f32,
    /// Horas que a história fez passar de uma vez (a febre) e que o corpo não paga.
    pub pular: f32,
    pub vida_numero: u32,
}

impl Default for Vida {
    fn default() -> Self {
        Self {
            consciencia: 78.0,
            fome: 38.0,
            sono: 25.0,
            embriaguez: 0.0,
            calor: 0.0,
            copeques: 9,
            relogio_do_pai: true,
            paes: 0,
            lebres: 0,
            peixes: 0,
            lacos: 0,
            armados: Vec::new(),
            advertencias: 0,
            esmolas: 0,
            rezas: 0,
            velas: 0,
            ressaca: 0.0,
            dormiu: 0.0,
            molhado: 0.0,
            graus: 20.0,
            pular: 0.0,
            vida_numero: 1,
        }
    }
}

/// O desfecho de quem deixa a consciência chegar a zero: não se escolhe mais nada.
pub const COLAPSO: &str = "COLAPSO\n\nO delírio venceu.\nRaskólnikov foi achado na rua, falando com gente que não estava lá.";

pub fn dinheiro(copeques: i32) -> String {
    let plural = |n: i32, um: &str, muitos: &str| format!("{n} {}", if n == 1 { um } else { muitos });
    match (copeques / 100, copeques % 100) {
        (0, 0) => "nem um copeque".into(),
        (0, c) => plural(c, "copeque", "copeques"),
        (r, 0) => plural(r, "rublo", "rublos"),
        (r, c) => format!("{} e {}", plural(r, "rublo", "rublos"), plural(c, "copeque", "copeques")),
    }
}

impl Vida {
    /// Sem consciência nenhuma não há mais o que escolher: a vida acaba ali.
    pub fn colapso(&self) -> Option<&'static str> {
        (self.consciencia <= 0.0).then_some(COLAPSO)
    }

    pub fn pesar(&mut self, delta: f32) {
        self.consciencia = (self.consciencia + delta).clamp(0.0, 100.0);
    }

    pub fn pagar(&mut self, copeques: i32) -> bool {
        let pode = self.copeques >= copeques;
        if pode {
            self.copeques -= copeques;
        }
        pode
    }

    /// O estado em palavras, do jeito que um homem se sente, não em números.
    pub fn estado(&self) -> Vec<&'static str> {
        let faixas = [
            (self.fome > 80.0, "faminto"),
            (self.fome > 55.0 && self.fome <= 80.0, "com fome"),
            (self.sono > 80.0, "exausto"),
            (self.embriaguez > 30.0, "bêbado"),
            (self.molhado > 60.0, "encharcado"),
            (self.graus > 29.0 && self.molhado <= 60.0, "sufocado pelo calor"),
            (self.consciencia < 25.0, "à beira do delírio"),
            ((25.0..50.0).contains(&self.consciencia), "a consciência pesa"),
            (self.calor > 40.0, "a polícia repara em você"),
        ];
        faixas.into_iter().filter(|(vale, _)| *vale).map(|(_, texto)| texto).collect()
    }

    pub fn bolsos(&self) -> String {
        let mut itens = vec![dinheiro(self.copeques)];
        let conta = |n: u32, um: &str, muitos: &str| (n > 0).then(|| if n == 1 { um.to_string() } else { format!("{n} {muitos}") });
        itens.extend(self.relogio_do_pai.then(|| "o relógio do pai".to_string()));
        itens.extend(conta(self.paes, "um pão", "pães"));
        itens.extend(conta(self.lacos, "um laço", "laços"));
        itens.extend(conta(self.lebres, "uma lebre", "lebres"));
        itens.extend(conta(self.peixes, "um peixe", "peixes"));
        itens.join(" · ")
    }

    /// O corpo cobra pelas horas que passam.
    pub fn passar(&mut self, horas: f32, noite: f32) {
        let acordado = (horas - self.dormiu).max(0.0);
        self.fome = (self.fome + 4.5 * acordado + 2.0 * (horas - acordado)).min(100.0);
        self.sono = if self.dormiu > 0.0 { 0.0 } else { (self.sono + 3.2 * acordado).min(100.0) };
        self.dormiu = 0.0;
        self.embriaguez = (self.embriaguez - 22.0 * horas).max(0.0);
        self.calor = (self.calor - 3.0 * horas).max(0.0);
        let mut peso = 0.0;
        if self.fome > 80.0 {
            peso += 1.2;
        }
        if self.sono > 85.0 {
            peso += 1.5;
        }
        // No escuro a consciência pesa mais.
        peso += 0.4 * noite;
        self.pesar(-peso * acordado);
    }

    /// O tempo que faz pesa no corpo: o calor cansa, a chuva encharca e a roupa molhada
    /// esfria. `chuva` vai de 0 a 1.
    pub fn expor(&mut self, horas: f32, graus: f32, chuva: f32) {
        self.graus = graus;
        self.sono = (self.sono + (graus - 27.0).max(0.0) * 0.35 * horas).min(100.0);
        // Dez minutos de chuva grossa encharcam; para secar, duas horas.
        self.molhado = (self.molhado + horas * (600.0 * chuva - 50.0 * (1.0 - chuva))).clamp(0.0, 100.0);
        if self.molhado > 60.0 {
            self.pesar(-0.6 * horas);
        }
    }

    fn amanhecer(&mut self) {
        self.pesar(-self.ressaca);
        (self.ressaca, self.rezas, self.velas, self.esmolas, self.advertencias) = (0.0, 0, 0, 0, 0);
    }

    /// Fator de velocidade: corpo fraco anda devagar.
    pub fn folego(&self) -> f32 {
        let fraco = if self.fome > 85.0 || self.sono > 90.0 { 0.8 } else { 1.0 };
        fraco * if self.embriaguez > 50.0 { 0.85 } else { 1.0 }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Sitio {
    Casa,
    Igreja,
    Taberna,
    Penhor,
    Feira,
    Agua,
    Mato,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Acao {
    Dormir,
    Rezar,
    Vela,
    Vodca,
    Sopa,
    Penhorar,
    Resgatar,
    Vender,
    Pescar,
    Armar,
    Conferir,
    Pao,
}

/// Onde as ações acontecem: centro, raio, tipo e o id do lugar.
#[derive(Resource, Default)]
struct Pontos(Vec<(Vec2, f32, Sitio, String)>);

const PENHOR: i32 = 115;
const RESGATE: i32 = 150;

fn ofertas(local: Option<Sitio>, lugar: &str, vida: &Vida, penhor_aberto: bool, agora: f32) -> [Option<Acao>; 2] {
    let pao = (vida.paes > 0 && vida.fome > 25.0).then_some(Acao::Pao);
    let Some(local) = local else { return [None, pao] };
    match local {
        Sitio::Casa => [Some(Acao::Dormir), pao],
        Sitio::Igreja => [Some(Acao::Rezar), Some(Acao::Vela)],
        Sitio::Taberna => [Some(Acao::Vodca), Some(Acao::Sopa)],
        Sitio::Penhor if !penhor_aberto => [None, pao],
        Sitio::Penhor if vida.relogio_do_pai => [Some(Acao::Penhorar), pao],
        Sitio::Penhor => [Some(Acao::Resgatar), pao],
        Sitio::Feira => [None, if vida.lebres + vida.peixes > 0 { Some(Acao::Vender) } else { pao }],
        Sitio::Agua => [Some(Acao::Pescar), pao],
        Sitio::Mato => {
            let armado = vida.armados.iter().any(|(onde, quando)| onde == lugar && agora - quando >= 0.0);
            [if armado { Some(Acao::Conferir) } else if vida.lacos > 0 { Some(Acao::Armar) } else { None }, pao]
        }
    }
}

impl Acao {
    fn rotulo(self, vida: &Vida) -> String {
        match self {
            Self::Dormir => "Subir ao cubículo e dormir".into(),
            Self::Rezar => "Entrar e rezar (1 hora)".into(),
            Self::Vela => "Acender uma vela (3 copeques)".into(),
            Self::Vodca => "Beber um copo de vodca (5 copeques)".into(),
            Self::Sopa => "Comer sopa de repolho com pão (8 copeques)".into(),
            Self::Penhorar => "Penhorar o relógio do pai".into(),
            Self::Resgatar => format!("Resgatar o relógio ({})", dinheiro(RESGATE)),
            Self::Vender => format!("Vender a caça ({})", dinheiro(vida.lebres as i32 * 25 + vida.peixes as i32 * 6)),
            Self::Pescar => "Pescar com linha de mão (1 hora)".into(),
            Self::Armar => "Armar um laço para lebre".into(),
            Self::Conferir => "Conferir o laço".into(),
            Self::Pao => "Comer um pão".into(),
        }
    }
}

/// Executa a ação e devolve o que Raskólnikov pensa dela, mais o som e o fato para a história.
fn executar(acao: Acao, lugar: &str, vida: &mut Vida, relogio: &mut Relogio, sorte: &mut Sorte) -> (&'static str, &'static str, Option<&'static str>) {
    let agora = relogio.dia as f32 * 24.0 + relogio.hora;
    let liso = |vida: &mut Vida, preco: i32| !vida.pagar(preco);
    match acao {
        Acao::Dormir => {
            let horas = if relogio.hora < 7.0 { 7.0 - relogio.hora } else { 31.0 - relogio.hora }.min(11.0);
            relogio.avancar(horas);
            vida.dormiu = horas;
            if vida.consciencia > 45.0 {
                vida.pesar(5.0);
                ("Dormi como uma pedra. O sofá é curto, o teto é baixo, mas dormi.", "porta", Some("dormiu"))
            } else {
                vida.pesar(-4.0);
                ("Sonhei com um cavalo apanhando até cair. Acordei molhado de suor.", "porta", Some("dormiu"))
            }
        }
        Acao::Rezar => {
            relogio.avancar(1.0);
            vida.pesar([6.0, 3.0, 1.0][vida.rezas.min(2) as usize]);
            vida.rezas += 1;
            ("Cera, incenso, um velho cantando baixo. Por um instante o peso cede.", "sino", Some("rezou"))
        }
        Acao::Vela if vida.velas >= 2 => ("Já acendi as minhas velas hoje. Não se compra sossego por atacado.", "", None),
        Acao::Vela if liso(vida, 3) => ("Três copeques. Nem isso.", "", None),
        Acao::Vela => {
            vida.velas += 1;
            vida.pesar(2.0);
            ("Uma vela pelo pai. A chama treme, mas pega.", "moedas", Some("rezou"))
        }
        Acao::Vodca if liso(vida, 5) => ("Cinco copeques por um copo, e eu não tenho cinco copeques.", "", None),
        Acao::Vodca => {
            vida.embriaguez = (vida.embriaguez + 35.0).min(100.0);
            vida.sono = (vida.sono + 8.0).min(100.0);
            vida.ressaca += 2.5;
            vida.pesar(3.0);
            ("Queima e depois amolece tudo. Agora entendo os que moram aqui dentro.", "gole", Some("bebeu"))
        }
        Acao::Sopa if liso(vida, 8) => ("Oito copeques pela sopa. Fico só com o cheiro.", "", None),
        Acao::Sopa => {
            relogio.avancar(0.5);
            vida.fome = (vida.fome - 65.0).max(0.0);
            ("Sopa rala, pão preto. Há dias não comia nada quente.", "gole", Some("comeu"))
        }
        Acao::Penhorar => {
            vida.relogio_do_pai = false;
            vida.copeques += PENHOR;
            ("Um rublo e quinze, com o juro do mês já descontado. A velha conta as moedas duas vezes.", "moedas", Some("penhorou"))
        }
        Acao::Resgatar if liso(vida, RESGATE) => ("Ela não abre a corrente sem ver o dinheiro inteiro.", "", None),
        Acao::Resgatar => {
            vida.relogio_do_pai = true;
            vida.pesar(4.0);
            ("O relógio do pai de volta no bolso. Pesa menos do que eu lembrava.", "relogio", Some("resgatou"))
        }
        Acao::Vender => {
            vida.copeques += vida.lebres as i32 * 25 + vida.peixes as i32 * 6;
            (vida.lebres, vida.peixes) = (0, 0);
            ("O feirante pesou tudo na mão e pagou sem olhar para mim.", "moedas", Some("vendeu"))
        }
        Acao::Pescar => {
            relogio.avancar(1.0);
            // No lusco-fusco o peixe sobe.
            let chance = if relogio.sol().y < 0.2 { 75 } else { 50 };
            if sorte.ate(100) < chance {
                vida.peixes += 1;
                ("Uma perca pequena. Na feira dão alguns copeques por ela.", "agua", Some("pescou"))
            } else {
                ("Uma hora olhando a água suja. Nada. Só a água me olhando de volta.", "agua", None)
            }
        }
        Acao::Armar => {
            vida.lacos -= 1;
            vida.armados.push((lugar.to_string(), agora));
            ("Laço de crina na trilha, entre duas moitas. Agora é esperar umas horas.", "laco", Some("armou"))
        }
        Acao::Conferir => {
            let Some(i) = vida.armados.iter().position(|(onde, _)| onde == lugar) else { return ("", "", None) };
            if agora - vida.armados[i].1 < 3.0 {
                return ("Cedo demais. A lebre não vem com gente por perto.", "", None);
            }
            vida.armados.remove(i);
            vida.lacos += 1;
            if sorte.ate(100) < 60 {
                vida.lebres += 1;
                ("Uma lebre no laço. Ainda quente. Vinte e cinco copeques na Siénnaia.", "laco", Some("cacou"))
            } else {
                ("O laço está como deixei. Recolho e tento em outro ponto.", "laco", None)
            }
        }
        Acao::Pao => {
            vida.paes -= 1;
            vida.fome = (vida.fome - 30.0).max(0.0);
            ("Pão preto, meio azedo. Desce.", "", Some("comeu"))
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Vida>()
        .init_resource::<Dicas>()
        .init_resource::<Fim>()
        .init_resource::<Pontos>()
        .add_message::<Fala>()
        .add_message::<Som>()
        .add_message::<Empurrao>()
        .add_message::<Viagem>()
        .add_message::<Susto>()
        .add_message::<Isca>()
        .add_message::<Comeu>()
        .add_message::<Flagrante>()
        .configure_sets(Update, (Fase::Historia, Fase::Coisas, Fase::Lugares, Fase::Gente, Fase::Bichos).chain().after(MoverJogador))
        .add_systems(Startup, marcar)
        .add_systems(
            Update,
            (
                (|mut dicas: ResMut<Dicas>| *dicas = Dicas::default()).after(MoverJogador).before(Fase::Historia),
                agir.in_set(Fase::Lugares),
                (viver, sentir, recomecar).chain().after(Fase::Bichos),
            ),
        );
}

fn marcar(mapa: Res<Mapa>, mut pontos: ResMut<Pontos>) {
    let mut por = |id: &str, raio: f32, local: Sitio, no_alvo: bool| {
        if let Some(l) = mapa.lugar(id) {
            pontos.0.push((if no_alvo { l.alvo } else { l.vista }, raio, local, id.to_string()));
        }
    };
    por("stoliarny", 9.0, Sitio::Casa, false);
    por("taberna", 9.0, Sitio::Taberna, false);
    por("velha", 9.0, Sitio::Penhor, false);
    por("siennaia", 42.0, Sitio::Feira, true);
    por("cemiterio", 30.0, Sitio::Igreja, true);
    for id in ["ponte_kokushkin", "canal", "ponte_vozniessienski", "nieva", "tutchkov", "ponte_egito"] {
        por(id, 14.0, Sitio::Agua, false);
    }
    for id in ["udielnaia", "vladimirka"] {
        por(id, 80.0, Sitio::Mato, true);
    }
    for (id, raio) in [("salvador", 36.0_f32), ("isaac", 66.0), ("pedro_paulo", 42.0)] {
        if let Some(m) = mapa.marcos.get(id) {
            // Igreja grande se alcança da calçada: o raio cobre a planta toda.
            pontos.0.push((m.centro, raio.max(m.meio.length() + 8.0), Sitio::Igreja, id.to_string()));
        }
    }
}

fn agir(
    mut intencao: ResMut<Intencao>,
    mut dicas: ResMut<Dicas>,
    pontos: Res<Pontos>,
    fim: Res<Fim>,
    mut vida: ResMut<Vida>,
    mut relogio: ResMut<Relogio>,
    mut historia: ResMut<Historia>,
    jogador: Single<&Transform, With<Jogador>>,
    mut sons: MessageWriter<Som>,
    mut sorte: Local<Option<Sorte>>,
) {
    if fim.0.is_some() {
        return;
    }
    let aqui = jogador.translation.xz();
    let perto = pontos.0.iter().find(|(p, raio, ..)| p.distance_squared(aqui) < raio * raio);
    let lugar = perto.map_or("", |p| p.3.as_str());
    let agora = relogio.dia as f32 * 24.0 + relogio.hora;
    // A velha atende do ensaio até a noite do crime; depois, a porta é da polícia.
    let penhor_aberto = historia.ocorreu("fresta") && !historia.ocorreu("crime");
    let [e, q] = ofertas(perto.map(|p| p.2), lugar, &vida, penhor_aberto, agora);
    // Só disputa um botão que a história não tenha pedido antes.
    let escolhida = [(e, dicas.e.is_none(), intencao.interagir), (q, dicas.q.is_none(), intencao.alternativa)]
        .into_iter()
        .find_map(|(acao, livre, apertou)| acao.filter(|_| livre && apertou));
    if let (Some(acao), true) = (e, dicas.e.is_none()) {
        dicas.e = Some(acao.rotulo(&vida));
    }
    if let (Some(acao), true) = (q, dicas.q.is_none()) {
        dicas.q = Some(acao.rotulo(&vida));
    }
    let Some(acao) = escolhida else { return };
    (intencao.interagir, intencao.alternativa) = (false, false);
    let sorte = sorte.get_or_insert_with(|| Sorte::nova(vida.vida_numero as u64 * 7919 + 13));
    let (pensamento, som, fato) = executar(acao, lugar, &mut vida, &mut relogio, sorte);
    if !pensamento.is_empty() {
        historia.pensamentos.push_back(pensamento.into());
    }
    if !som.is_empty() {
        sons.write(Som::aqui(som, 0.8));
    }
    if let Some(fato) = fato {
        historia.registrar(fato);
    }
}

fn viver(relogio: Res<Relogio>, atmosfera: Res<Atmosfera>, mut vida: ResMut<Vida>, mut fim: ResMut<Fim>, mut antes: Local<Option<(u32, f32)>>) {
    let agora = relogio.dia as f32 * 24.0 + relogio.hora;
    let (dia, ultima) = antes.unwrap_or((relogio.dia, agora));
    *antes = Some((relogio.dia, agora));
    // Recomeçar volta o relógio; aí não há tempo a cobrar.
    let corridas = agora - ultima;
    if corridas > 0.0 {
        // Os dias de febre passam sem fome nem sono: alguém deu de comer na colher.
        let horas = (corridas - std::mem::take(&mut vida.pular)).max(0.0);
        vida.passar(horas, atmosfera.noite);
        vida.expor(horas, atmosfera.graus, atmosfera.chuva);
        if relogio.dia != dia {
            vida.amanhecer();
        }
    }
    // Vale também para o que a história tira de uma vez, com o relógio parado.
    if fim.0.is_none() {
        fim.0 = vida.colapso().map(str::to_owned);
    }
}

/// A consciência não aparece em número: o mundo perde a cor e o coração se ouve.
fn sentir(tempo: Res<Time>, vida: Res<Vida>, mut camera: Single<&mut ColorGrading, With<Camera3d>>, mut sons: MessageWriter<Som>, mut batida: Local<f32>) {
    let t = ((vida.consciencia - 8.0) / 52.0).clamp(0.0, 1.0);
    let cor = 0.28 + 0.84 * t * t * (3.0 - 2.0 * t);
    if (camera.global.post_saturation - cor).abs() > 0.004 {
        camera.global.post_saturation = cor;
    }
    if vida.consciencia < 30.0 {
        *batida -= tempo.delta_secs();
        if *batida <= 0.0 {
            *batida = 0.9 + vida.consciencia / 30.0;
            sons.write(Som::aqui("coracao", 0.9 - vida.consciencia / 60.0));
        }
    }
}

fn recomecar(
    mut intencao: ResMut<Intencao>,
    mut fim: ResMut<Fim>,
    mut vida: ResMut<Vida>,
    mut relogio: ResMut<Relogio>,
    mut historia: ResMut<Historia>,
    mapa: Res<Mapa>,
    mut viagens: MessageWriter<Viagem>,
) {
    if fim.0.is_none() || !intencao.interagir {
        return;
    }
    intencao.interagir = false;
    fim.0 = None;
    *vida = Vida { vida_numero: vida.vida_numero + 1, ..default() };
    (relogio.hora, relogio.dia) = (19.0, 1);
    historia.recomecar();
    viagens.write(Viagem { para: mapa.rota[0], olhar: mapa.ponto_na_rota(15.0) });
}

#[cfg(test)]
mod testes {
    use super::*;

    fn relogio(hora: f32) -> Relogio {
        Relogio { hora, dia: 1, ritmo: 0.0 }
    }

    #[test]
    fn dinheiro_por_extenso() {
        assert_eq!(dinheiro(0), "nem um copeque");
        assert_eq!(dinheiro(1), "1 copeque");
        assert_eq!(dinheiro(115), "1 rublo e 15 copeques");
        assert_eq!(dinheiro(200), "2 rublos");
    }

    #[test]
    fn calor_cansa_e_chuva_encharca() {
        let (mut fresco, mut abafado) = (Vida::default(), Vida::default());
        fresco.expor(4.0, 20.0, 0.0);
        abafado.expor(4.0, 33.0, 0.0);
        assert!(abafado.sono > fresco.sono + 5.0, "quatro horas de calor cansam");
        assert!(abafado.estado().contains(&"sufocado pelo calor") && !fresco.estado().contains(&"sufocado pelo calor"));

        let mut na_chuva = Vida::default();
        let antes = na_chuva.consciencia;
        na_chuva.expor(0.2, 15.0, 1.0);
        assert!(na_chuva.estado().contains(&"encharcado"), "doze minutos de aguaceiro: {}", na_chuva.molhado);
        na_chuva.expor(1.0, 15.0, 1.0);
        assert!(na_chuva.consciencia < antes, "roupa molhada pesa");
        na_chuva.expor(2.5, 22.0, 0.0);
        assert!(!na_chuva.estado().contains(&"encharcado"), "duas horas e meia depois ainda molhado: {}", na_chuva.molhado);
    }

    #[test]
    fn fome_e_noite_pesam_na_consciencia() {
        let mut de_dia = Vida { fome: 90.0, ..default() };
        let mut de_noite = de_dia.clone();
        de_dia.passar(4.0, 0.0);
        de_noite.passar(4.0, 1.0);
        assert!(de_dia.consciencia < 78.0, "fome extrema corrói");
        assert!(de_noite.consciencia < de_dia.consciencia, "no escuro pesa mais");
        assert!(de_dia.estado().contains(&"faminto"));
    }

    #[test]
    fn dormir_descansa_e_vira_o_dia() {
        let (mut vida, mut r, mut sorte) = (Vida { sono: 90.0, ..default() }, relogio(23.0), Sorte::nova(1));
        let (_, _, fato) = executar(Acao::Dormir, "stoliarny", &mut vida, &mut r, &mut sorte);
        assert_eq!((fato, r.dia, r.hora), (Some("dormiu"), 2, 7.0));
        let fome = vida.fome;
        vida.passar(8.0, 1.0);
        assert_eq!(vida.sono, 0.0);
        assert!(vida.fome - fome < 20.0, "dormindo a fome cresce devagar");
    }

    #[test]
    fn penhor_e_resgate() {
        let (mut vida, mut r, mut sorte) = (Vida::default(), relogio(19.0), Sorte::nova(1));
        assert_eq!(ofertas(Some(Sitio::Penhor), "velha", &vida, false, 0.0)[0], None, "a velha só atende depois da campainha");
        assert_eq!(ofertas(Some(Sitio::Penhor), "velha", &vida, true, 0.0)[0], Some(Acao::Penhorar));
        executar(Acao::Penhorar, "velha", &mut vida, &mut r, &mut sorte);
        assert_eq!((vida.copeques, vida.relogio_do_pai), (9 + PENHOR, false));
        assert_eq!(ofertas(Some(Sitio::Penhor), "velha", &vida, true, 0.0)[0], Some(Acao::Resgatar));
        let (_, _, fato) = executar(Acao::Resgatar, "velha", &mut vida, &mut r, &mut sorte);
        assert_eq!((fato, vida.relogio_do_pai), (None, false), "sem o dinheiro inteiro não há resgate");
    }

    #[test]
    fn taberna_cobra_e_a_ressaca_vem_de_manha() {
        let (mut vida, mut r, mut sorte) = (Vida { copeques: 12, ..default() }, relogio(20.0), Sorte::nova(1));
        executar(Acao::Vodca, "taberna", &mut vida, &mut r, &mut sorte);
        executar(Acao::Vodca, "taberna", &mut vida, &mut r, &mut sorte);
        assert_eq!(vida.copeques, 2);
        let antes = vida.consciencia;
        let (_, _, fato) = executar(Acao::Vodca, "taberna", &mut vida, &mut r, &mut sorte);
        assert_eq!((fato, vida.consciencia), (None, antes), "sem dinheiro não bebe");
        assert!(vida.embriaguez > 60.0);
        vida.amanhecer();
        assert!(vida.consciencia < antes);
    }

    #[test]
    fn laco_precisa_de_tempo_e_volta_para_o_bolso() {
        let (mut vida, mut r, mut sorte) = (Vida { lacos: 1, ..default() }, relogio(5.0), Sorte::nova(4));
        assert_eq!(ofertas(Some(Sitio::Mato), "udielnaia", &vida, false, 29.0)[0], Some(Acao::Armar));
        executar(Acao::Armar, "udielnaia", &mut vida, &mut r, &mut sorte);
        assert_eq!(ofertas(Some(Sitio::Mato), "udielnaia", &vida, false, 29.5)[0], Some(Acao::Conferir));
        executar(Acao::Conferir, "udielnaia", &mut vida, &mut r, &mut sorte);
        assert_eq!((vida.lacos, vida.armados.len()), (0, 1), "antes de três horas o laço fica");
        r.avancar(4.0);
        executar(Acao::Conferir, "udielnaia", &mut vida, &mut r, &mut sorte);
        assert_eq!((vida.lacos, vida.armados.len()), (1, 0));
    }
}
