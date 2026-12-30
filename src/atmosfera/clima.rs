//! O tempo que faz: vento, nuvens, chuva, trovoada, neblina e o calor que se acumula.
//!
//! Tudo sai de um modelo caótico pequeno da atmosfera (Lorenz, 1984): três números que
//! nunca se repetem, e em que um desvio mínimo no começo dá outro verão inteiro. O calor
//! cresce nos dias parados, a frente chega, a chuva lava a rua e o ciclo recomeça sem hora
//! marcada. A mesma semente dá sempre o mesmo tempo: no modo online basta combinar a
//! semente e o relógio, e os raios seguem como eventos.

use bevy::prelude::*;

use crate::{config::Config, jogo::eventos::Historia, atmosfera::luz::Relogio, mundo::malha::suave, mundo::mapa::Sorte};

/// Horas de jogo por unidade de tempo do modelo. Com 3,5 uma pancada de chuva dura duas ou
/// três horas e volta, em média, a cada dez.
const HORAS_POR_UNIDADE: f32 = 3.5;
/// Passo de integração, em unidades do modelo.
const PASSO: f32 = 0.02;
/// Segundos reais para o ar chegar ao que o modelo pede: nada muda de um quadro para outro.
const INERCIA: f32 = 6.0;

/// Lorenz 84: x é a força do vento de oeste; y e z, as duas fases das frentes que passam.
fn derivada(s: Vec3) -> Vec3 {
    const A: f32 = 0.25;
    const B: f32 = 4.0;
    const F: f32 = 8.0;
    const G: f32 = 1.0;
    Vec3::new(-s.y * s.y - s.z * s.z - A * s.x + A * F, s.x * s.y - B * s.x * s.z - s.y + G, B * s.x * s.y + s.x * s.z - s.z)
}

fn passo(s: Vec3, dt: f32) -> Vec3 {
    let k1 = derivada(s);
    let k2 = derivada(s + k1 * (dt * 0.5));
    let k3 = derivada(s + k2 * (dt * 0.5));
    let k4 = derivada(s + k3 * dt);
    s + (k1 + 2.0 * k2 + 2.0 * k3 + k4) * (dt / 6.0)
}

/// Ruído contínuo de uma dimensão, entre -1 e 1: o sobe e desce das rajadas.
fn ruido(t: f32) -> f32 {
    let valor = |i: i32| ((i.wrapping_mul(374_761_393) ^ (i >> 13)).wrapping_mul(1_274_126_177) & 0xffff) as f32 / 32_767.5 - 1.0;
    let (i, f) = (t.floor() as i32, t.fract());
    let f = f * f * (3.0 - 2.0 * f);
    valor(i) + (valor(i + 1) - valor(i)) * f
}

/// O que está no ar num instante.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Quadro {
    /// Para onde o vento sopra (x leste, y sul).
    pub rumo: Vec2,
    /// 0 calmaria, 1 vendaval.
    pub vento: f32,
    /// Fração do céu coberta.
    pub nuvens: f32,
    pub chuva: f32,
}

impl Quadro {
    fn do_modelo(s: Vec3) -> Self {
        let frente = s.yz().length();
        // O vento reinante vem do mar, a oeste; cada frente o faz rodar para um lado e para o outro.
        let giro = 1.1 * s.z.atan2(s.y).sin() + 0.45 * (s.x - 1.0);
        Self {
            rumo: Vec2::from_angle(giro),
            // Venta com a frente que passa e também nos dias limpos de vento firme do mar.
            vento: (0.12 + 0.52 * suave(0.7, 2.2, frente) + 0.45 * suave(1.45, 2.25, s.x)).min(1.0),
            nuvens: 0.06 + 0.94 * suave(0.85, 1.8, frente),
            chuva: suave(1.58, 2.25, frente),
        }
    }

    fn rumo_a(self, alvo: Self, t: f32) -> Self {
        Self {
            rumo: self.rumo.lerp(alvo.rumo, t).normalize_or(alvo.rumo),
            vento: self.vento + (alvo.vento - self.vento) * t,
            nuvens: self.nuvens + (alvo.nuvens - self.nuvens) * t,
            chuva: self.chuva + (alvo.chuva - self.chuva) * t,
        }
    }
}

/// O tempo resumido numa palavra: serve à linha de comando, às missões e a quem reage a ele.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tempo {
    Abafado,
    #[default]
    Limpo,
    Nublado,
    Garoa,
    Chuva,
    Tempestade,
    Neblina,
    Ventania,
}

impl Tempo {
    pub const NOMES: [(&str, Tempo); 8] = [
        ("abafado", Tempo::Abafado),
        ("limpo", Tempo::Limpo),
        ("nublado", Tempo::Nublado),
        ("garoa", Tempo::Garoa),
        ("chuva", Tempo::Chuva),
        ("tempestade", Tempo::Tempestade),
        ("neblina", Tempo::Neblina),
        ("ventania", Tempo::Ventania),
    ];

    pub fn de(nome: &str) -> Option<Self> {
        Self::NOMES.iter().find(|(n, _)| *n == nome).map(|&(_, tempo)| tempo)
    }

    /// O que Raskólnikov pensa quando o tempo vira.
    fn pensamento(self) -> &'static str {
        match self {
            Tempo::Abafado => "O calor voltou. Cal, poeira, tijolo, e nenhum vento.",
            Tempo::Limpo => "O céu abriu. Dá para respirar um pouco.",
            Tempo::Nublado => "O céu fechou. Vem coisa do lado do mar.",
            Tempo::Garoa => "Começou a pingar.",
            Tempo::Chuva => "Chuva, enfim. As ruas se esvaziam.",
            Tempo::Tempestade => "Trovoada. A cidade inteira se encolhe debaixo dos portões.",
            Tempo::Neblina => "Bruma do rio. Ninguém vê ninguém.",
            Tempo::Ventania => "Vento de oeste. Com vento assim a água sobe.",
        }
    }

    /// (ar, neblina, chão molhado, calor acumulado) de um tempo imposto.
    fn retrato(self) -> (Quadro, f32, f32, f32) {
        let ar = |graus: f32, vento: f32, nuvens: f32, chuva: f32| Quadro { rumo: Vec2::from_angle(graus.to_radians()), vento, nuvens, chuva };
        match self {
            Tempo::Abafado => (ar(20.0, 0.07, 0.05, 0.0), 0.0, 0.0, 1.0),
            Tempo::Limpo => (ar(10.0, 0.28, 0.18, 0.0), 0.0, 0.0, 0.3),
            Tempo::Nublado => (ar(-20.0, 0.38, 0.85, 0.0), 0.0, 0.1, 0.2),
            Tempo::Garoa => (ar(-30.0, 0.30, 0.95, 0.30), 0.15, 0.7, 0.1),
            Tempo::Chuva => (ar(-10.0, 0.48, 1.0, 0.65), 0.0, 1.0, 0.0),
            Tempo::Tempestade => (ar(30.0, 0.95, 1.0, 1.0), 0.0, 1.0, 0.0),
            Tempo::Neblina => (ar(0.0, 0.05, 0.55, 0.0), 1.0, 0.45, 0.0),
            Tempo::Ventania => (ar(15.0, 0.92, 0.55, 0.0), 0.0, 0.0, 0.1),
        }
    }
}

/// Um raio caiu: o clarão é imediato, o trovão chega depois, conforme a distância.
#[derive(Message, Clone, Copy, Debug)]
pub struct Raio {
    /// Metros até o jogador.
    pub distancia: f32,
}

#[derive(Resource)]
pub struct Clima {
    estado: Vec3,
    /// Tempo imposto pela linha de comando ou por uma cena da história.
    fixo: Option<Tempo>,
    /// O que está no ar agora, já sem degraus.
    pub ar: Quadro,
    pub neblina: f32,
    /// 0 seco, 1 encharcado.
    pub molhado: f32,
    /// Calor acumulado nos dias parados: 0 fresco, 1 sufocante.
    pub abafo: f32,
    /// Rajada do momento: multiplica a força do vento, em torno de 1.
    pub rajada: f32,
    /// Clarão de relâmpago, de 0 a 1.
    pub clarao: f32,
    /// O risco do raio no céu: de que lado caiu (radianos) e com que brilho se vê daqui.
    /// Raio distante não mostra risco, só o clarão por trás das nuvens.
    pub risco: Vec2,
    /// Para as fotos de conferência: segura o clarão aceso.
    clarao_preso: bool,
    /// (idade em segundos, força) do último raio.
    raio: Option<(f32, f32)>,
    espera: f32,
    sopro: f32,
    sorte: Sorte,
}

impl Clima {
    pub fn novo(semente: u64) -> Self {
        let mut sorte = Sorte::nova(semente);
        // Começa em qualquer ponto do atrator: anda um tempo sorteado antes de valer.
        let mut estado = Vec3::new(sorte.entre(0.6, 1.6), sorte.entre(-0.6, 0.6), sorte.entre(-0.6, 0.6));
        for _ in 0..(400 + sorte.ate(3000)) {
            estado = passo(estado, PASSO);
        }
        // O romance abre numa tarde de calor parado: segue até achar céu limpo e ar quieto.
        let mut ar = Quadro::do_modelo(estado);
        for _ in 0..4000 {
            if ar.nuvens < 0.2 && ar.vento < 0.3 {
                break;
            }
            estado = passo(estado, PASSO);
            ar = Quadro::do_modelo(estado);
        }
        Self {
            estado,
            fixo: None,
            ar,
            neblina: 0.0,
            molhado: ar.chuva,
            abafo: sorte.entre(0.8, 0.95),
            rajada: 1.0,
            clarao: 0.0,
            risco: Vec2::ZERO,
            clarao_preso: false,
            raio: None,
            espera: 8.0,
            sopro: sorte.entre(0.0, 500.0),
            sorte,
        }
    }

    /// Impõe um tempo (ou devolve o comando ao modelo, com `None`). A passagem é gradual.
    pub fn impor(&mut self, tempo: Option<Tempo>) {
        self.fixo = tempo;
    }

    /// Como `impor`, mas já: para começar o jogo num tempo escolhido.
    pub fn firmar(&mut self, tempo: Tempo) {
        let (ar, neblina, molhado, abafo) = tempo.retrato();
        (self.fixo, self.ar, self.neblina, self.molhado, self.abafo) = (Some(tempo), ar, neblina, molhado, abafo);
    }

    fn alvo(&self) -> Quadro {
        self.fixo.map_or_else(|| Quadro::do_modelo(self.estado), |tempo| tempo.retrato().0)
    }

    /// Faz o tempo andar `horas` de jogo. `hora` é a hora do dia, para o sol que seca e esquenta.
    pub fn avancar(&mut self, horas: f32, hora: f32) {
        let mut resta = horas / HORAS_POR_UNIDADE;
        while resta > 0.0 {
            let dt = resta.min(PASSO);
            self.estado = passo(self.estado, dt);
            resta -= dt;
        }
        if self.fixo.is_some() {
            return;
        }
        let ar = Quadro::do_modelo(self.estado);
        let sol = insolacao(hora) * (1.0 - ar.nuvens);
        // Dez minutos de chuva encharcam; para secar, horas de sol e vento.
        let seca = 0.12 + 0.5 * sol + 0.25 * ar.vento;
        self.molhado = (self.molhado + horas * (6.0 * ar.chuva - seca * (1.0 - ar.chuva))).clamp(0.0, 1.0);
        // O calor cresce com sol e ar parado, e demora a sair das pedras: a noite também é
        // abafada. Só a chuva o leva de uma vez.
        let parado = (1.0 - ar.nuvens).powf(0.6) * (1.0 - 0.6 * suave(0.25, 0.7, ar.vento));
        let demora = if parado > self.abafo { 2.5 / (0.3 + 0.7 * insolacao(hora)) } else { 9.0 };
        self.abafo = (self.abafo + horas * ((parado - self.abafo) / demora - 0.5 * ar.chuva)).clamp(0.0, 1.0);
    }

    /// A parte que corre no tempo real: o ar se acomoda, as rajadas vêm e vão, os raios caem.
    pub fn respirar(&mut self, dt: f32, hora: f32) -> Option<Raio> {
        let alvo = self.alvo();
        let t = 1.0 - (-dt / INERCIA).exp();
        self.ar = self.ar.rumo_a(alvo, t);
        let neblina = match self.fixo {
            Some(tempo) => {
                let (_, neblina, molhado, abafo) = tempo.retrato();
                self.molhado += (molhado - self.molhado) * t;
                self.abafo += (abafo - self.abafo) * t;
                neblina
            }
            // Neblina de madrugada, quando o ar parou e a rua ou o rio estão úmidos.
            None => {
                let madrugada = suave(0.5, 3.0, hora) * (1.0 - suave(6.0, 8.5, hora));
                let umido = 0.25 + 0.75 * self.molhado.max(self.ar.nuvens * 0.5);
                madrugada * (1.0 - suave(0.18, 0.38, self.ar.vento)) * umido
            }
        };
        self.neblina += (neblina - self.neblina) * t;

        // Rajadas: quanto mais carregado o céu, mais desigual o vento.
        self.sopro += dt * (0.22 + 0.5 * self.ar.vento);
        let turbulencia = 0.30 + 0.40 * suave(0.3, 0.9, self.ar.nuvens);
        self.rajada = 1.0 + turbulencia * (0.65 * ruido(self.sopro) + 0.35 * ruido(self.sopro * 2.7 + 31.0));

        let mut caiu = None;
        if self.ar.chuva > 0.55 {
            self.espera -= dt;
            if self.espera <= 0.0 {
                // Com a chuva no auge os raios caem mais juntos e mais perto.
                let longe = self.sorte.entre(0.25, 1.0);
                let distancia = 300.0 + 6500.0 * longe * longe * (1.6 - self.ar.chuva);
                self.espera = self.sorte.entre(5.0, 24.0) / (0.4 + self.ar.chuva);
                self.raio = Some((0.0, 1.0 / (1.0 + distancia / 1800.0)));
                self.risco.x = self.sorte.entre(-std::f32::consts::PI, std::f32::consts::PI);
                caiu = Some(Raio { distancia });
            }
        }
        self.clarao = match &mut self.raio {
            Some((idade, forca)) if *idade < 0.9 => {
                *idade += dt;
                // O relâmpago pisca: um golpe e dois ecos mais fracos.
                let golpe = |inicio: f32, queda: f32| if *idade >= inicio { (-(*idade - inicio) * queda).exp() } else { 0.0 };
                *forca * (golpe(0.0, 14.0) + 0.8 * golpe(0.11, 20.0) + 0.5 * golpe(0.26, 16.0)).min(1.0)
            }
            _ => 0.0,
        };
        // O risco só se vê nos raios que caem a menos de uns quatro quilômetros.
        let perto = self.raio.map_or(0.0, |(_, forca)| suave(0.3, 0.55, forca));
        self.risco.y = if self.clarao > 0.0 { perto * (self.clarao * 1.6).min(1.0) } else { 0.0 };
        if self.clarao_preso {
            self.clarao = 0.8;
            self.risco.y = 1.0;
        }
        caiu
    }

    /// Vento do momento, com a rajada: rumo vezes força.
    pub fn vento(&self) -> Vec2 {
        self.ar.rumo * (self.ar.vento * self.rajada).max(0.0)
    }

    pub fn tempo(&self) -> Tempo {
        let ar = self.ar;
        if ar.chuva > 0.75 {
            Tempo::Tempestade
        } else if ar.chuva > 0.4 {
            Tempo::Chuva
        } else if ar.chuva > 0.06 {
            Tempo::Garoa
        } else if self.neblina > 0.45 {
            Tempo::Neblina
        } else if ar.vento > 0.7 {
            Tempo::Ventania
        } else if ar.nuvens > 0.6 {
            Tempo::Nublado
        } else if self.abafo > 0.5 && ar.vento < 0.35 {
            Tempo::Abafado
        } else {
            Tempo::Limpo
        }
    }

    /// Graus Celsius à sombra, num julho de Petersburgo.
    pub fn temperatura(&self, hora: f32) -> f32 {
        let sol = insolacao(hora);
        17.5 + 7.5 * sol + 8.0 * self.abafo - 3.5 * self.ar.nuvens * sol - 4.0 * self.ar.chuva
    }
}

/// Quanto o sol esquenta a cada hora do dia, de 0 a 1; o pico vem depois do meio-dia.
fn insolacao(hora: f32) -> f32 {
    (0.5 + 0.5 * ((hora - 15.0) / 24.0 * std::f32::consts::TAU).cos()).powf(1.5)
}

pub fn plugin(app: &mut App) {
    let config = app.world().resource::<Config>();
    let semente = config.semente.unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1865, |d| d.as_nanos() as u64));
    let mut clima = Clima::novo(semente);
    match config.clima.as_deref() {
        Some("relampago") => {
            clima.firmar(Tempo::Tempestade);
            clima.clarao_preso = true;
            // Para a foto: o raio cai para o norte, que é para onde as vistas costumam olhar.
            clima.risco.x = config.semente.map_or(-1.4, |s| s as f32 * 0.37);
        }
        Some(nome) => clima.firmar(Tempo::de(nome).expect("a linha de comando já conferiu o nome")),
        // Nos modos automáticos o relógio não anda; o tempo fica firme para as fotos se compararem.
        None if config.automatico() => clima.firmar(Tempo::Limpo),
        None => {}
    }
    info!("clima: semente {semente}, começa {:?}", clima.tempo());
    let joga = !config.automatico();
    app.insert_resource(clima).add_message::<Raio>().add_systems(Update, notar.run_if(move || joga));
}

/// Quando o tempo vira e se firma por um quarto de minuto, o protagonista repara. Também
/// atende a história, quando uma cena pede um tempo (a tempestade da última noite).
fn notar(tempo: Res<Time>, mut clima: ResMut<Clima>, mut historia: ResMut<Historia>, mut visto: Local<Option<(Tempo, Tempo, f32)>>) {
    if let Some(pedido) = historia.tempo.take() {
        clima.impor(Tempo::de(&pedido));
    }
    let agora = clima.tempo();
    let (dito, candidato, desde) = visto.get_or_insert((agora, agora, 0.0));
    if agora != *candidato {
        (*candidato, *desde) = (agora, tempo.elapsed_secs());
    } else if agora != *dito && tempo.elapsed_secs() - *desde > 15.0 {
        *dito = agora;
        historia.pensamentos.push_back(agora.pensamento().into());
    }
}

/// Entra na fila de `luz`, entre o relógio andar e a luz ser pintada.
pub fn evoluir(tempo: Res<Time>, relogio: Res<Relogio>, mut clima: ResMut<Clima>, mut raios: MessageWriter<Raio>, mut antes: Local<Option<f32>>) {
    let total = relogio.dia as f32 * 24.0 + relogio.hora;
    let horas = antes.map_or(0.0, |a| (total - a).max(0.0));
    *antes = Some(total);
    if horas > 0.0 {
        clima.avancar(horas, relogio.hora);
    }
    if let Some(raio) = clima.respirar(tempo.delta_secs(), relogio.hora) {
        raios.write(raio);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Anda `horas` de jogo em passos de três minutos, chamando `ver` a cada um.
    fn correr(clima: &mut Clima, horas: f32, mut ver: impl FnMut(&Clima, f32)) {
        let mut hora = 12.0;
        for _ in 0..(horas / 0.05) as usize {
            hora = (hora + 0.05) % 24.0;
            clima.avancar(0.05, hora);
            // Seis segundos reais por passo, como no jogo (uma hora dura dois minutos).
            clima.respirar(6.0, hora);
            ver(clima, hora);
        }
    }

    #[test]
    fn o_tempo_nunca_sai_dos_limites() {
        for semente in [1, 2, 1865] {
            let mut clima = Clima::novo(semente);
            correr(&mut clima, 2000.0, |c, hora| {
                assert!(c.estado.length() < 4.0, "o modelo fugiu: {:?}", c.estado);
                for v in [c.ar.vento, c.ar.nuvens, c.ar.chuva, c.neblina, c.molhado, c.abafo] {
                    assert!((0.0..=1.0).contains(&v), "fora de 0 a 1: {v}");
                }
                assert!((c.ar.rumo.length() - 1.0).abs() < 1e-3);
                assert!((8.0..40.0).contains(&c.temperatura(hora)), "temperatura absurda: {}", c.temperatura(hora));
            });
        }
    }

    #[test]
    fn um_desvio_minimo_no_comeco_da_outro_verao() {
        let mut a = Vec3::new(1.0, 0.4, 0.2);
        for _ in 0..2000 {
            a = passo(a, PASSO);
        }
        let mut b = a + Vec3::new(1e-5, 0.0, 0.0);
        let mut maior: f32 = 0.0;
        for _ in 0..6000 {
            (a, b) = (passo(a, PASSO), passo(b, PASSO));
            maior = maior.max(a.distance(b));
        }
        assert!(maior > 1.0, "os dois verões ficaram iguais: afastamento máximo {maior}");
    }

    #[test]
    fn todo_verao_comeca_abafado() {
        for semente in 0..40 {
            assert_eq!(Clima::novo(semente).tempo(), Tempo::Abafado, "semente {semente}");
        }
    }

    #[test]
    fn a_mesma_semente_da_o_mesmo_tempo() {
        let (mut a, mut b, mut c) = (Clima::novo(77), Clima::novo(77), Clima::novo(78));
        let (mut va, mut vb, mut vc) = (Vec::new(), Vec::new(), Vec::new());
        correr(&mut a, 200.0, |x, _| va.push((x.ar, x.molhado, x.clarao)));
        correr(&mut b, 200.0, |x, _| vb.push((x.ar, x.molhado, x.clarao)));
        correr(&mut c, 200.0, |x, _| vc.push((x.ar, x.molhado, x.clarao)));
        assert_eq!(va, vb);
        assert_ne!(va, vc);
    }

    #[test]
    fn chove_as_vezes_e_nao_sempre() {
        for semente in [3, 40, 500] {
            let mut clima = Clima::novo(semente);
            let (mut passos, mut chuva, mut temporal, mut limpo, mut calmo, mut vendaval, mut abafado, mut neblina, mut raios) = (0, 0, 0, 0, 0, 0, 0, 0, 0);
            let mut por_tempo = [0usize; 8];
            let mut hora = 12.0;
            for _ in 0..(3000.0 / 0.05) as usize {
                hora = (hora + 0.05) % 24.0;
                clima.avancar(0.05, hora);
                raios += clima.respirar(6.0, hora).is_some() as usize;
                passos += 1;
                por_tempo[Tempo::NOMES.iter().position(|&(_, t)| t == clima.tempo()).unwrap()] += 1;
                chuva += (clima.ar.chuva > 0.2) as usize;
                temporal += (clima.tempo() == Tempo::Tempestade) as usize;
                limpo += (clima.ar.nuvens < 0.35) as usize;
                calmo += (clima.ar.vento < 0.25) as usize;
                vendaval += (clima.ar.vento > 0.65) as usize;
                abafado += (clima.tempo() == Tempo::Abafado) as usize;
                neblina += (clima.tempo() == Tempo::Neblina) as usize;
            }
            let parte = |n: usize| n as f32 / passos as f32;
            println!("semente {semente}: {:?}", Tempo::NOMES.iter().zip(por_tempo).map(|(&(nome, _), n)| format!("{nome} {:.0}%", 100.0 * parte(n))).collect::<Vec<_>>());
            println!(
                "semente {semente}: chuva {:.2}, temporal {:.3}, limpo {:.2}, calmo {:.2}, vendaval {:.2}, abafado {:.2}, neblina {:.3}, raios {raios}",
                parte(chuva), parte(temporal), parte(limpo), parte(calmo), parte(vendaval), parte(abafado), parte(neblina)
            );
            assert!((0.06..0.30).contains(&parte(chuva)), "chuva em {:.2} do tempo", parte(chuva));
            assert!((0.005..0.12).contains(&parte(temporal)), "temporal em {:.3} do tempo", parte(temporal));
            assert!(parte(limpo) > 0.2, "céu limpo só em {:.2} do tempo", parte(limpo));
            assert!(parte(calmo) > 0.03 && parte(vendaval) > 0.02, "falta calmaria ou vendaval");
            assert!(parte(abafado) > 0.02, "nunca fica abafado: {:.3}", parte(abafado));
            assert!(parte(neblina) > 0.002, "nunca há neblina: {:.4}", parte(neblina));
            assert!(raios > 20, "quase não caiu raio: {raios}");
        }
    }

    #[test]
    fn o_tempo_muda_sem_saltos() {
        let mut clima = Clima::novo(9);
        let mut antes = (clima.ar, clima.neblina, clima.molhado);
        correr(&mut clima, 600.0, |c, _| {
            let agora = (c.ar, c.neblina, c.molhado);
            let saltos = [agora.0.vento - antes.0.vento, agora.0.nuvens - antes.0.nuvens, agora.0.chuva - antes.0.chuva, agora.1 - antes.1];
            assert!(saltos.iter().all(|d| d.abs() < 0.12), "salto de um passo para o outro: {saltos:?}");
            assert!(agora.0.rumo.dot(antes.0.rumo) > 0.9, "o vento virou de uma vez");
            antes = agora;
        });
    }

    #[test]
    fn chuva_molha_e_sol_seca() {
        let mut clima = Clima::novo(5);
        clima.firmar(Tempo::Limpo);
        assert_eq!(clima.molhado, 0.0);
        clima.impor(Some(Tempo::Chuva));
        for _ in 0..600 {
            clima.respirar(0.1, 14.0);
        }
        assert!(clima.molhado > 0.95 && clima.ar.chuva > 0.6, "um minuto de chuva e a rua seca: {}", clima.molhado);
        assert_eq!(clima.tempo(), Tempo::Chuva);
        // Devolvido ao modelo num dia de sol, o chão seca em algumas horas.
        clima.impor(None);
        clima.estado = Vec3::new(2.0, 0.3, 0.3);
        let antes = clima.molhado;
        clima.avancar(0.5, 14.0);
        assert!(clima.molhado < antes, "meia hora de sol e nada secou");
    }

    #[test]
    fn raio_cai_so_na_chuva_grossa_e_o_clarao_se_apaga() {
        let mut clima = Clima::novo(11);
        clima.firmar(Tempo::Nublado);
        assert!((0..3000).all(|_| clima.respirar(0.1, 20.0).is_none()), "raio em céu só nublado");
        clima.firmar(Tempo::Tempestade);
        let caiu = (0..3000).filter_map(|_| clima.respirar(0.1, 20.0)).collect::<Vec<_>>();
        assert!(caiu.len() > 5, "cinco minutos de tempestade e {} raios", caiu.len());
        assert!(caiu.iter().all(|r| (300.0..8000.0).contains(&r.distancia)));
        clima.firmar(Tempo::Limpo);
        for _ in 0..40 {
            clima.respirar(0.05, 20.0);
        }
        assert_eq!(clima.clarao, 0.0, "o clarão ficou aceso");
    }

    #[test]
    fn todo_nome_de_tempo_e_reconhecido() {
        for (nome, tempo) in Tempo::NOMES {
            assert_eq!(Tempo::de(nome), Some(tempo));
            let mut clima = Clima::novo(1);
            clima.firmar(tempo);
            assert_eq!(clima.tempo(), tempo, "{nome} não se reconhece");
        }
        assert_eq!(Tempo::de("neve"), None);
    }
}
