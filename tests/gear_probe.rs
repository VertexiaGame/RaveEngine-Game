use RaveEngineLib::common::game::assets::meshdata::{load_obj_preserve_origin, mesh_bounds};

fn repo_file(relative: &str) -> Option<Vec<u8>> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative);
    std::fs::read(path).ok()
}

#[test]
fn probe_gear_and_hat() {
    for rel in [
        "../VERTIGO-Website/assets/uploads/shop/gear/1007.obj",
        "../VERTIGO-Website/assets/uploads/shop/hat/1001.obj",
    ] {
        let Some(bytes) = repo_file(rel) else {
            eprintln!("{rel}: MISSING FILE");
            continue;
        };
        match load_obj_preserve_origin(&bytes) {
            Ok(d) => {
                eprintln!(
                    "{rel}: bytes={} positions={} normals={} uvs={} indices={} tris={} bounds={:?}",
                    bytes.len(),
                    d.positions.len(),
                    d.normals.len(),
                    d.uvs.len(),
                    d.indices.len(),
                    d.indices.len() / 3,
                    mesh_bounds(&d)
                );
            }
            Err(e) => eprintln!("{rel}: ERROR {e}"),
        }
    }
}
