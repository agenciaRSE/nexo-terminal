use nexo_terminal::router::*;

fn models() -> Vec<Model> {
    vec![
        Model::new(Provider::Codex, "fast", Tier::Quick),
        Model::new(Provider::Codex, "code", Tier::Standard),
        Model::new(Provider::Codex, "expert", Tier::Deep),
        Model::new(Provider::Claude, "haiku", Tier::Quick),
        Model::new(Provider::Claude, "sonnet", Tier::Standard),
        Model::new(Provider::Claude, "opus", Tier::Deep),
    ]
}

#[test]
fn uses_words_instead_of_matching_substrings() {
    for (prompt, role) in [
        ("¿Qué comando lista los archivos ocultos?", Agent::Shell),
        ("Corrige este error de compilación en Rust", Agent::Debug),
        (
            "Revisa el diff de esta función y busca regresiones",
            Agent::Review,
        ),
        ("Diseña la arquitectura de un servicio", Agent::Plan),
        ("Implement a streaming parser in Rust", Agent::Code),
        ("Why does this build fail with exit code 1?", Agent::Debug),
        ("Plan a database migration with rollback", Agent::Plan),
        ("¿Cómo salgo de la terminal?", Agent::Shell),
        ("git status", Agent::Shell),
    ] {
        let plan = route(&Request::new(prompt), &models(), &[]).unwrap();
        assert_eq!(plan.steps[0].agent, role, "{prompt}");
        assert!(!plan.reason.is_empty());
    }
}

#[test]
fn picks_by_complexity_and_strategy() {
    let mut req = Request::new("Lista archivos de esta carpeta");
    assert_eq!(
        route(&req, &models(), &[]).unwrap().steps[0].model.tier,
        Tier::Quick
    );
    req.prompt = "Implementa un servidor en Rust".into();
    assert_eq!(
        route(&req, &models(), &[]).unwrap().steps[0].model.tier,
        Tier::Standard
    );
    req.prompt = "Planifica la arquitectura distribuida y la migración sin interrupciones".into();
    assert_eq!(
        route(&req, &models(), &[]).unwrap().steps[0].model.tier,
        Tier::Deep
    );
    req.strategy = Strategy::Fast;
    assert_eq!(
        route(&req, &models(), &[]).unwrap().steps[0].model.tier,
        Tier::Quick
    );
    req.strategy = Strategy::Quality;
    assert_eq!(
        route(&req, &models(), &[]).unwrap().steps[0].model.tier,
        Tier::Deep
    );
}

#[test]
fn honors_overrides_and_never_switches_a_pinned_provider() {
    let mut req = Request::new("git status");
    req.agent = Some(Agent::Plan);
    req.model = Some("claude:sonnet".into());
    req.review = true;
    let plan = route(&req, &models(), &[]).unwrap();
    assert_eq!(plan.steps.len(), 2);
    assert_eq!(plan.steps[0].agent, Agent::Plan);
    assert_eq!(plan.steps[1].agent, Agent::Review);
    assert!(plan.steps.iter().all(|s| s.model.id == "sonnet"));
    req.provider = Some(Provider::Ollama);
    assert!(route(&req, &models(), &[]).is_err());
    req.model = None;
    assert!(route(&req, &models(), &[]).is_err());
    req.provider = None;
    req.model = Some("codex:--exec".into());
    assert!(route(&req, &models(), &[]).is_err());
}

#[test]
fn can_defer_to_an_independent_reviewer_and_use_past_results() {
    let mut req = Request::new("Escribe un script en Python");
    req.review = true;
    let plan = route(&req, &models(), &[]).unwrap();
    assert_eq!(plan.steps[0].model.provider, Provider::Codex);
    assert_eq!(plan.steps[1].model.provider, Provider::Claude);
    let mut recent = History {
        key: "codex:code".into(),
        agent: Agent::Code,
        count: 1,
        errors: 1,
        avg_ms: 30000,
        rated: 0,
        helpful: 0,
    };
    assert_eq!(route(&req, &models(), &[recent.clone()]).unwrap(), plan);
    recent.count = 6;
    recent.errors = 4;
    assert_eq!(
        route(&req, &models(), &[recent]).unwrap().steps[0]
            .model
            .provider,
        Provider::Claude
    );
}

#[test]
fn optional_quality_feedback_changes_only_the_matching_role_after_enough_votes() {
    let mut req = Request::new("Escribe un script en Python");
    let mut past = History {
        key: "claude:sonnet".into(),
        agent: Agent::Code,
        count: 5,
        errors: 0,
        avg_ms: 300,
        rated: 2,
        helpful: 2,
    };
    let pick = |r: &Request, h: &History| {
        route(r, &models(), std::slice::from_ref(h))
            .unwrap()
            .steps
            .remove(0)
            .model
            .provider
    };
    assert_eq!(pick(&req, &past), Provider::Codex);
    past.rated = 3;
    past.helpful = 3;
    assert_eq!(pick(&req, &past), Provider::Claude);
    past.agent = Agent::Review;
    assert_eq!(pick(&req, &past), Provider::Codex);
    past.agent = Agent::Code;
    req.model = Some("codex:code".into());
    assert_eq!(pick(&req, &past), Provider::Codex);
}

#[test]
fn refuses_missing_models_and_unbounded_input() {
    assert!(route(&Request::new("ls"), &[], &[]).is_err());
    assert!(route(&Request::new("  "), &models(), &[]).is_err());
    assert!(route(&Request::new(&"a".repeat(100_000)), &models(), &[]).is_err());
}

#[test]
fn nested_text_does_not_change_role_or_contact_a_cloud_provider() {
    let mut req = Request::new("Explica el comando pwd");
    req.context = "audit error audit error plan review architecture".into();
    req.provider = Some(Provider::Ollama);
    req.review = true;
    let mut catalog = models();
    catalog.push(Model::new(Provider::Ollama, "qwen:7b", Tier::Standard));
    let plan = route(&req, &catalog, &[]).unwrap();
    assert_eq!(plan.steps[0].agent, Agent::Shell);
    assert!(
        plan.steps
            .iter()
            .all(|s| s.model.provider == Provider::Ollama)
    );
}
