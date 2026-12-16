use animator_effects::new_material;
use animator_look::{default_composite, default_world, shared_library};
use animator_shader_editor::{CATALOGS, node_doc, node_title};
use rikka_i18n::I18n;
use rikka_shader_graph::{NodeKind, Scope};

#[test]
fn every_node_the_editor_offers_is_worded() {
    I18n::builder()
        .embedded(CATALOGS)
        .embedded(animator_effects::CATALOGS)
        .locale("en")
        .install()
        .expect("the catalogs load");
    let library = shared_library();
    let graphs = [
        default_world(library).expect("the world builds"),
        default_composite(library).expect("the composite builds"),
        new_material(library).expect("the material builds"),
    ];
    let mut missing = Vec::new();
    for graph in &graphs {
        let kinds = graph
            .catalog(library, &Scope::Main)
            .into_iter()
            .map(|entry| entry.kind)
            .chain([
                NodeKind::Call("missing".to_owned()),
                NodeKind::FunctionInput("value".to_owned()),
                NodeKind::FunctionOutput("value".to_owned()),
            ]);
        for kind in kinds {
            let title = node_title(graph, library, &kind);
            let doc = node_doc(graph, library, &kind);
            let doc = doc.as_deref().unwrap_or_default();
            if title.contains("animator.") || doc.contains("animator.") || title.is_empty() {
                missing.push(format!(
                    "{title} | {doc} | {} | {}",
                    kind.title(library),
                    kind.doc(library)
                ));
            }
        }
    }
    missing.sort();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "{} nodes lack wording:\n{}",
        missing.len(),
        missing.join("\n")
    );
}
