//! Modo emenda (tecla j): toca só a volta do loop (os últimos segundos e os
//! primeiros) e para, para conferir se o vídeo emenda bem. Não repete
//! sozinho: o j toca de novo e o Esc volta ao loop normal. Trocando de
//! vídeo, o modo continua e toca a emenda do novo.

/// Segundos tocados de cada lado da emenda.
pub const SIDE_SECS: f64 = 2.0;
/// Vídeos mais curtos que isto não entram no modo (a emenda seria o vídeo
/// todo).
pub const MIN_DURATION: f64 = 5.0;
/// Se o pulo para o fim não acontecer neste tempo, desiste e para.
const SEEK_TIMEOUT_SECS: f64 = 3.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    /// Trocou de vídeo: esperando saber a duração do novo para tocar a emenda.
    Waiting,
    /// Pediu ao mpv o pulo para perto do fim; esperando chegar lá.
    Seeking,
    /// Tocando o fim do vídeo.
    End,
    /// Voltou ao começo (o loop do mpv): tocando o começo.
    Start,
    /// Tocou a emenda e está parado.
    Held,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seam {
    pub phase: Phase,
    /// Duração do vídeo (fixa enquanto o modo dura).
    pub duration: f64,
    /// Segundos desde o último j (para desistir de um pulo que não veio).
    pub elapsed: f64,
}

impl Seam {
    pub fn new(duration: f64) -> Self {
        Seam {
            phase: Phase::Seeking,
            duration,
            elapsed: 0.0,
        }
    }

    /// Depois de trocar de vídeo: o modo continua, esperando a duração.
    pub fn waiting() -> Self {
        Seam {
            phase: Phase::Waiting,
            duration: 0.0,
            elapsed: 0.0,
        }
    }

    /// Onde começar a tocar: `SIDE_SECS` antes do fim.
    pub fn start_at(&self) -> f64 {
        (self.duration - SIDE_SECS).max(0.0)
    }

    /// Próxima fase, dada a posição atual do vídeo (`pos`, em segundos).
    pub fn step(&self, pos: Option<f64>) -> Phase {
        let Some(pos) = pos else {
            return self.phase;
        };
        match self.phase {
            // Chegou perto do fim (o mpv ainda pode estar mostrando a posição
            // antiga logo depois do pedido)
            Phase::Seeking if pos >= self.start_at() - 0.5 => Phase::End,
            Phase::Seeking if self.elapsed > SEEK_TIMEOUT_SECS => Phase::Held,
            // A posição caiu para perto de zero: o loop voltou ao começo
            Phase::End if pos < SIDE_SECS / 2.0 => Phase::Start,
            Phase::Start if pos >= SIDE_SECS => Phase::Held,
            phase => phase,
        }
    }

    /// O vídeo fica parado (já tocou a emenda).
    pub fn held(&self) -> bool {
        self.phase == Phase::Held
    }

    /// Onde a posição cai na janela da emenda (0 = `SIDE_SECS` antes do fim,
    /// 0,5 = a emenda, 1 = `SIDE_SECS` depois do começo).
    pub fn fraction(&self, pos: Option<f64>) -> f32 {
        let window = 2.0 * SIDE_SECS;
        let t = match (self.phase, pos) {
            (Phase::Waiting | Phase::Seeking, _) | (_, None) => 0.0,
            (_, Some(p)) if p >= self.start_at() - 0.5 => (p - self.start_at()) / window,
            (_, Some(p)) => (SIDE_SECS + p) / window,
        };
        t.clamp(0.0, 1.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toca_a_emenda_e_para() {
        let mut s = Seam::new(30.0);
        assert_eq!(s.start_at(), 28.0);
        // Logo depois do pedido, o mpv ainda mostra a posição antiga
        assert_eq!(s.step(Some(0.4)), Phase::Seeking);
        assert_eq!(s.step(Some(12.0)), Phase::Seeking);
        assert_eq!(s.step(Some(28.0)), Phase::End);
        s.phase = Phase::End;
        assert_eq!(s.fraction(Some(29.0)), 0.25);
        assert_eq!(s.step(Some(29.9)), Phase::End);
        // O loop do mpv voltou ao começo
        assert_eq!(s.step(Some(0.03)), Phase::Start);
        s.phase = Phase::Start;
        assert_eq!(s.fraction(Some(1.0)), 0.75);
        assert_eq!(s.step(Some(1.9)), Phase::Start);
        assert_eq!(s.step(Some(2.0)), Phase::Held);
        s.phase = Phase::Held;
        assert!(s.held());
        // Parado, não sai mais sozinho
        assert_eq!(s.step(Some(29.0)), Phase::Held);
    }

    #[test]
    fn esperando_o_novo_video() {
        let s = Seam::waiting();
        assert_eq!(s.step(Some(0.5)), Phase::Waiting);
        assert_eq!(s.fraction(Some(0.5)), 0.0);
    }

    #[test]
    fn desiste_se_o_pulo_nao_vem() {
        let mut s = Seam::new(30.0);
        s.elapsed = 3.5;
        assert_eq!(s.step(Some(5.0)), Phase::Held);
        assert_eq!(s.step(None), Phase::Seeking);
    }
}
