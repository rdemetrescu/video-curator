//! Trabalho em segundo plano com progresso (análise de cores, prévias da
//! galeria): uma thread que atualiza um estado compartilhado, lido pela
//! interface a cada quadro, e que pode ser cancelada.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Um trabalho rodando numa thread. Descartá-lo pede o cancelamento (o
/// trabalho decide quando parar, consultando [`Worker::cancelled`]).
pub struct Job<S> {
    shared: Arc<Mutex<S>>,
    cancel: Arc<AtomicBool>,
}

/// O lado da thread: atualiza o estado e sabe se foi cancelada.
pub struct Worker<S> {
    shared: Arc<Mutex<S>>,
    cancel: Arc<AtomicBool>,
}

impl<S: Send + 'static> Job<S> {
    /// Começa `work` numa thread, com o estado inicial `state`.
    pub fn spawn(state: S, work: impl FnOnce(Worker<S>) + Send + 'static) -> Self {
        let shared = Arc::new(Mutex::new(state));
        let cancel = Arc::new(AtomicBool::new(false));
        let worker = Worker {
            shared: shared.clone(),
            cancel: cancel.clone(),
        };
        std::thread::spawn(move || work(worker));
        Job { shared, cancel }
    }

    /// Lê ou muda o estado.
    pub fn with<R>(&self, f: impl FnOnce(&mut S) -> R) -> R {
        f(&mut self.shared.lock().unwrap())
    }
}

impl<S> Drop for Job<S> {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl<S> Worker<S> {
    /// Lê ou muda o estado.
    pub fn with<R>(&self, f: impl FnOnce(&mut S) -> R) -> R {
        f(&mut self.shared.lock().unwrap())
    }

    /// O dono descartou o trabalho.
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// Chama `f` para cada item, em até `workers` threads ao mesmo tempo (cada
/// uma pega o próximo item livre). Para de pegar itens novos quando `stop`
/// responde `true`. Volta quando todos terminarem.
pub fn for_each_parallel<T: Sync>(
    items: &[T],
    workers: usize,
    stop: impl Fn() -> bool + Sync,
    f: impl Fn(&T) + Sync,
) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..workers.clamp(1, items.len().max(1)) {
            s.spawn(|| {
                while !stop() {
                    let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) else {
                        break;
                    };
                    f(item);
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paralelo_passa_por_todos_os_itens_uma_vez() {
        let items: Vec<usize> = (0..100).collect();
        let seen = Mutex::new(Vec::new());
        for_each_parallel(&items, 4, || false, |i| seen.lock().unwrap().push(*i));
        let mut seen = seen.into_inner().unwrap();
        seen.sort();
        assert_eq!(seen, items);
    }

    #[test]
    fn paralelo_respeita_o_stop() {
        let count = AtomicUsize::new(0);
        for_each_parallel(
            &[1, 2, 3],
            2,
            || true,
            |_| {
                count.fetch_add(1, Ordering::Relaxed);
            },
        );
        assert_eq!(count.load(Ordering::Relaxed), 0);
    }
}
