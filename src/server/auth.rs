use bevy::prelude::*;

const AUTH_WORKERS: usize = 16;
const AUTH_QUEUE_CAP: usize = 64;

struct AuthWorkers {
    tx: crossbeam_channel::Sender<(u64, String)>,
    rx: std::sync::Mutex<
        crossbeam_channel::Receiver<(
            u64,
            Result<
                (
                    crate::common::net::auth::ValidateResponse,
                    crate::common::net::avatar::AvatarAppearance,
                ),
                String,
            >,
        )>,
    >,
}

impl AuthWorkers {
    fn start(
        allow_unauthenticated: bool,
        trusted: crate::common::net::auth::PlaytestIdentity,
    ) -> Self {
        let (job_tx, job_rx) = crossbeam_channel::bounded::<(u64, String)>(AUTH_QUEUE_CAP);
        let (res_tx, res_rx) = crossbeam_channel::bounded::<(
            u64,
            Result<
                (
                    crate::common::net::auth::ValidateResponse,
                    crate::common::net::avatar::AvatarAppearance,
                ),
                String,
            >,
        )>(AUTH_QUEUE_CAP);
        for _ in 0..AUTH_WORKERS {
            let job_rx = job_rx.clone();
            let res_tx = res_tx.clone();
            let trusted = trusted.clone();
            std::thread::spawn(move || {
                while let Ok((client_id, ukey)) = job_rx.recv() {
                    let result = crate::common::net::avatar::fetch_bundle_with_trusted(
                        &ukey,
                        allow_unauthenticated,
                        &trusted,
                    );
                    let _ = res_tx.send((client_id, result));
                }
            });
        }
        Self {
            tx: job_tx,
            rx: std::sync::Mutex::new(res_rx),
        }
    }
}

#[derive(Resource, Default)]

pub struct AuthWorkerPool(Option<std::sync::Arc<AuthWorkers>>);

impl AuthWorkerPool {
    pub fn ensure_started(
        &mut self,
        allow_unauthenticated: bool,
        trusted: &crate::common::net::auth::PlaytestIdentity,
    ) {
        if self.0.is_none() {
            self.0 = Some(std::sync::Arc::new(AuthWorkers::start(
                allow_unauthenticated,
                trusted.clone(),
            )));
        }
    }

    pub fn submit(&self, client_id: u64, ukey: String) -> bool {
        match &self.0 {
            Some(workers) => workers.tx.try_send((client_id, ukey)).is_ok(),
            None => false,
        }
    }

    pub fn drain_results(
        &self,
    ) -> Vec<(
        u64,
        Result<
            (
                crate::common::net::auth::ValidateResponse,
                crate::common::net::avatar::AvatarAppearance,
            ),
            String,
        >,
    )> {
        let mut out = Vec::new();
        self.drain_results_into(&mut out);
        out
    }

    pub fn drain_results_into(
        &self,
        out: &mut Vec<(
            u64,
            Result<
                (
                    crate::common::net::auth::ValidateResponse,
                    crate::common::net::avatar::AvatarAppearance,
                ),
                String,
            >,
        )>,
    ) {
        out.clear();
        if let Some(workers) = &self.0 {
            if let Ok(rx) = workers.rx.lock() {
                out.extend(rx.try_iter());
            }
        }
    }
}
