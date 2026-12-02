use super::components::{GizmoAssets, GizmoConfiguration};
use bevy::prelude::*;
pub(crate) fn configuration_changed(
    previous: &mut Option<GizmoConfiguration>,
    current: GizmoConfiguration,
) -> bool {
    if previous.as_ref() == Some(&current) {
        return false;
    }
    *previous = Some(current);
    true
}
pub(crate) fn ensure_gizmo_assets<'a>(
    cache: &'a mut Option<GizmoAssets>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> &'a GizmoAssets {
    cache.get_or_insert_with(|| GizmoAssets {
        materials: [
            materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.0, 0.0),
                unlit: true,
                ..default()
            }),
            materials.add(StandardMaterial {
                base_color: Color::srgb(0.0, 1.0, 0.0),
                unlit: true,
                ..default()
            }),
            materials.add(StandardMaterial {
                base_color: Color::srgb(0.0, 0.0, 1.0),
                unlit: true,
                ..default()
            }),
        ],
        move_mesh: meshes.add(Cone {
            radius: 0.4,
            height: 1.0,
        }),
        size_mesh: meshes.add(Sphere::new(0.4)),
        rotate_mesh: meshes.add(Torus {
            minor_radius: 0.1,
            major_radius: 3.5,
        }),
        rotate_pick_mesh: meshes.add(Torus {
            minor_radius: 0.4,
            major_radius: 3.5,
        }),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::*;
    use crate::studio::tools::ToolState;
    #[test]
    fn reuses_gizmo_assets() {
        let mut cache = None;
        let mut meshes = Assets::<Mesh>::default();
        let mut materials = Assets::<StandardMaterial>::default();
        ensure_gizmo_assets(&mut cache, &mut meshes, &mut materials);
        let mesh_count = meshes.len();
        let material_count = materials.len();
        ensure_gizmo_assets(&mut cache, &mut meshes, &mut materials);
        assert_eq!(meshes.len(), mesh_count);
        assert_eq!(materials.len(), material_count);
        assert_eq!(mesh_count, 4);
        assert_eq!(material_count, 3);
    }
    #[test]
    fn rebuilds_only_when_configuration_changes() {
        let configuration = GizmoConfiguration {
            selected_entity: Some(Entity::from_bits(1)),
            tool: ToolState::Move,
            physics_state: crate::common::game::physics::PhysicsSimulationState::Stopped,
            playtesting: false,
        };
        let mut previous = None;
        assert!(configuration_changed(&mut previous, configuration));
        assert!(!configuration_changed(&mut previous, configuration));
        assert!(configuration_changed(
            &mut previous,
            GizmoConfiguration {
                tool: ToolState::Rotate,
                ..configuration
            },
        ));
    }
}
