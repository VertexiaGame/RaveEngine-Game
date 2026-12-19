pub mod math;
pub mod move_drag;
pub mod part_drag;
pub mod snap;
pub use math::*;
pub use move_drag::*;
pub use part_drag::*;
pub use snap::*;

use super::{DragStartData, UndoCommand, UndoRedoHistory};
use bevy::prelude::*;

fn finish_transform_drag(
    starts: &[DragStartData],
    transforms: &mut Query<&mut Transform>,
    history: &mut UndoRedoHistory,
    cancel: bool,
) {
    let mut changes = Vec::new();
    for start in starts {
        if let Ok(mut transform) = transforms.get_mut(start.entity) {
            if *transform != start.local_transform {
                if cancel {
                    *transform = start.local_transform;
                } else {
                    changes.push(UndoCommand::TransformChange {
                        entity: start.entity,
                        old_transform: start.local_transform,
                        new_transform: *transform,
                    });
                }
            }
        }
    }
    history.push_commands(changes);
}
