use super::{Agents, Event};
use crate::router::{Agent, Provider, Request, route};
use anyhow::{Result, ensure};
use futures_util::future::join_all;
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Output {
    Answer,
    Project,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Session {
    pub id: u32,
    pub agent: Agent,
    pub model: String,
}

// The common input is represented once. Individual sessions cannot add turns,
// review another session, override the provider policy or change the assignment.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comparison {
    pub prompt: String,
    pub context: String,
    pub shell: String,
    pub output: Output,
    pub provider: Option<Provider>,
    pub sessions: Vec<Session>,
    #[serde(default)]
    pub retry: bool,
}

impl Agents {
    pub async fn compare(
        &self,
        comparison: Comparison,
        emit: impl Fn(u32, Event) + Sync,
    ) -> Result<()> {
        let Comparison {
            prompt,
            context,
            shell,
            output,
            provider,
            sessions,
            retry,
        } = comparison;
        ensure!(
            if retry {
                sessions.len() == 1
            } else {
                (2..=4).contains(&sessions.len())
            },
            "Elige entre dos y cuatro sesiones o reintenta una sola sesión."
        );
        let catalog = self.catalog.read().unwrap().clone();
        let common = Request {
            prompt,
            context,
            shell,
            provider,
            ..Request::default()
        };
        let mut seen = HashSet::new();
        let mut jobs = Vec::new();
        for session in &sessions {
            ensure!(
                seen.insert((session.agent, &session.model)),
                "Elige una combinación de agente y modelo distinta para cada sesión."
            );
            let req = Request {
                agent: Some(session.agent),
                model: Some(session.model.clone()),
                ..common.clone()
            };
            // Only a pinned model can be used, even if discovery changed
            // between showing the confirmation and starting this comparison.
            let step = route(&req, &catalog.models, &[])?.steps.remove(0);
            jobs.push(step);
        }
        let ids = sessions.iter().map(|s| s.id).collect::<Vec<_>>();
        let active = self.reserve(&ids)?;
        let (catalog, common, emit) = (&catalog, &common, &emit);
        let runs = active.into_iter().zip(jobs).map(|(job, step)| async move {
            let id = job.id;
            self.execute(job, catalog, common, vec![step], output, |e| emit(id, e))
                .await;
            emit(id, Event::End);
        });
        join_all(runs).await;
        Ok(())
    }
}
