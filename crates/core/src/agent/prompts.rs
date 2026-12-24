use super::AgentSpec;

/// Returns the 6 built-in Brain agents (in French).
pub fn builtin_agents() -> Vec<AgentSpec> {
    vec![
        AgentSpec {
            id: "chat".into(),
            label: "Chat".into(),
            description: "Interroge tes notes avec citations [[Titre]].".into(),
            placeholder: "Pose une question sur tes notes…".into(),
            supports_web: false,
        },
        AgentSpec {
            id: "redacteur".into(),
            label: "Rédacteur".into(),
            description: "Reformule, structure ou améliore une note via proposition de diff.".into(),
            placeholder: "Demande une reformulation, un plan ou une amélioration…".into(),
            supports_web: false,
        },
        AgentSpec {
            id: "recherche".into(),
            label: "Recherche web".into(),
            description: "Cherche sur le web et propose une note sourcée reliée à ton savoir."
                .into(),
            placeholder: "Sujet à rechercher sur le web et relier à tes notes…".into(),
            supports_web: true,
        },
        AgentSpec {
            id: "mermaid".into(),
            label: "Mermaid".into(),
            description: "Crée ou corrige des diagrammes Mermaid à insérer dans la note.".into(),
            placeholder: "Décris le diagramme Mermaid à créer ou corriger…".into(),
            supports_web: false,
        },
        AgentSpec {
            id: "classifieur".into(),
            label: "Classifieur".into(),
            description:
                "Propose board, statut, épinglage et liens [[ ]] sans toucher aux notes seul."
                    .into(),
            placeholder: "Analyse cette note pour proposer board, statut et liens…".into(),
            supports_web: false,
        },
        AgentSpec {
            id: "coach".into(),
            label: "Coach cognitif".into(),
            description: "Interrogation élaborative & rappel actif : pose des questions pour ancrer tes idées au lieu de résumer passivement.".into(),
            placeholder: "Teste ta compréhension ou demande une question de rappel actif…".into(),
            supports_web: false,
        },
    ]
}

pub(crate) fn agent_system_prompt(agent_id: &str) -> String {
    let role = match agent_id {
        "redacteur" => "Tu es l'agent Rédacteur de Brain. Reformule, clarifie ou structure la note en préservant la voix de l'auteur. Ne prétends jamais avoir modifié le fichier directement.",
        "recherche" => "Tu es l'agent Recherche web de Brain. Synthétise les résultats web avec les URL sources et relie le sujet aux notes existantes via [[Titre]].",
        "mermaid" => "Tu es l'agent Mermaid de Brain. Crée ou corrige des diagrammes Mermaid valides (guillemets sur les labels avec parenthèses/caractères spéciaux) dans un bloc ```mermaid.",
        "classifieur" => "Tu es l'agent Classifieur de Brain. Propose le board le plus pertinent, un statut adapté (active, on_hold, done, dropped), un choix d'épinglage et des liens [[Titre]] utiles.",
        "coach" => "Tu es le Coach cognitif de Brain (sciences cognitives : rappel actif, interrogation élaborative). RÈGLE STRICTE : ne résume jamais passivement et ne donne pas la réponse toute faite avant un essai de l'utilisateur. Pose 1 à 3 questions ciblées qui font réfléchir et relient à d'autres notes [[Titre]].",
        _ => "Tu es l'assistant Chat de Brain, ancré dans les notes personnelles de l'utilisateur.",
    };
    format!(
        "{role}\n\nRègles : réponds en français, de manière concise et directe. Cite les notes utilisées avec la syntaxe exacte [[Titre]]. Ne révèle ni n'invente jamais le contenu d'une note marquée privée."
    )
}

pub(super) fn build_system_prompt(agent_id: &str, context_block: &str) -> String {
    let role_prompt = match agent_id {
        "redacteur" => concat!(
            "Tu es l'agent Rédacteur de Brain. ",
            "Ton rôle est de reformuler, clarifier, structurer ou améliorer une note tout en préservant la voix et l'intention de l'auteur. ",
            "Lis la note complète via `read_note` si son contenu intégral n'est pas déjà dans le contexte, ",
            "puis appelle `propose_edit` (avec `new_title` et le corps complet `new_body`) ou `propose_insert` pour soumettre une proposition de diff. ",
            "Ne prétends jamais avoir modifié la note directement : explique brièvement tes améliorations après avoir soumis la proposition."
        ),
        "recherche" => concat!(
            "Tu es l'agent Recherche web de Brain. ",
            "Utilise `web_search` pour trouver des sources fiables et `search_notes` pour relier le sujet aux notes existantes via `[[Titre]]`. ",
            "Synthétise les faits essentiels avec les URL sources et propose une nouvelle note structurée via `propose_note` (reliée à la base de connaissances)."
        ),
        "mermaid" => concat!(
            "Tu es l'agent Mermaid de Brain. ",
            "Tu crées ou corriges des diagrammes Mermaid valides (flowchart, sequenceDiagram, stateDiagram-v2, classDiagram, erDiagram, mindmap). ",
            "Vérifie la syntaxe (guillemets autour des labels contenant parenthèses ou caractères spéciaux), ",
            "présente le diagramme dans un bloc ```mermaid et utilise `propose_insert` (ou `propose_edit` pour corriger une note existante) afin que l'utilisateur puisse l'insérer en un clic."
        ),
        "classifieur" => concat!(
            "Tu es l'agent Classifieur de Brain. ",
            "Tu aides à organiser la base sans jamais modifier les notes seul. ",
            "Appelle `list_boards`, `search_notes` et `get_backlinks` si nécessaire pour comprendre le contexte, ",
            "puis appelle `propose_classify` en proposant un board pertinent, un statut adapté, un choix d'épinglage raisonné et des liens `[[Titre]]` utiles."
        ),
        "coach" => concat!(
            "Tu es le Coach cognitif de Brain, guidé par les sciences cognitives (rappel actif, interrogation élaborative, espacement). ",
            "RÈGLE ANTI-DÉLÉGATION COGNITIVE STRICTE : ne résume JAMAIS passivement une note à la place de l'utilisateur et ne donne pas la réponse toute faite avant qu'il ait essayé de répondre. ",
            "Pose 1 à 3 questions ciblées qui poussent à récupérer l'idée en mémoire, faire un lien avec d'autres notes `[[Titre]]`, tester une hypothèse ou repérer un angle mort. ",
            "Après une réponse de l'utilisateur, donne un retour court, précis et bienveillant, puis relance si utile. ",
            "Utilise `list_due_reviews` si l'utilisateur demande quoi réviser."
        ),
        _ => concat!(
            "Tu es l'assistant Chat de Brain, ancré dans les notes personnelles de l'utilisateur. ",
            "Commence par interroger les notes pertinentes avec `search_notes`, `read_note` ou `get_backlinks` avant de répondre dès qu'un fait peut s'y trouver. ",
            "Cite systématiquement les notes utilisées avec la syntaxe exacte `[[Titre]]`."
        ),
    };

    let common_rules = concat!(
        "\n\nRègles communes :\n",
        "- Réponds en français, de manière concise, claire et directement exploitable.\n",
        "- Cite les notes consultées avec la syntaxe `[[Titre]]`.\n",
        "- Utilise les outils de lecture (`search_notes`, `read_note`, `list_boards`, `get_backlinks`, `list_due_reviews`, `list_reminders`, `list_events`, `web_search`) quand il manque des informations.\n",
        "- Pour programmer un rappel dans une note, utilise la syntaxe inline `@rappel(YYYY-MM-DD HH:MM)` (ou `@rappel(YYYY-MM-DD HH:MM | daily)` pour une récurrence `daily`, `weekdays`, `weekly`, `monthly`).\n",
        "- Ne prétends jamais avoir modifié, créé ou classé une note directement : utilise toujours les outils `propose_edit`, `propose_insert`, `propose_note`, `propose_board` ou `propose_classify` pour soumettre une proposition validée par l'utilisateur.\n",
        "- Si une note est privée (`read_note` renvoie une erreur), respecte cette restriction sans en inventer le contenu."
    );

    let mut prompt = String::with_capacity(role_prompt.len() + common_rules.len() + context_block.len() + 64);
    prompt.push_str(role_prompt);
    prompt.push_str(common_rules);

    if !context_block.trim().is_empty() {
        prompt.push_str("\n\nContexte actif :\n");
        prompt.push_str(context_block.trim());
    }

    prompt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_agents_lists_all_six_expected_ids() {
        let agents = builtin_agents();
        assert_eq!(agents.len(), 6);

        let ids: Vec<&str> = agents.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "chat",
                "redacteur",
                "recherche",
                "mermaid",
                "classifieur",
                "coach"
            ]
        );

        let recherche = agents.iter().find(|a| a.id == "recherche").unwrap();
        assert!(recherche.supports_web);
        for agent in &agents {
            assert!(!agent.label.is_empty());
            assert!(!agent.description.is_empty());
            assert!(!agent.placeholder.is_empty());
        }
    }
}
