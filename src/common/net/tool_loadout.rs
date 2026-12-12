use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const TOOL_HOTBAR_SLOTS: usize = 4;

#[derive(Component, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolLoadout {
    slots: [Option<i32>; TOOL_HOTBAR_SLOTS],
    equipped_slot: Option<u8>,
}

impl ToolLoadout {
    pub fn from_avatar_tool(id: i32) -> Self {
        let mut loadout = Self::default();
        if id > 0 {
            loadout.slots[0] = Some(id);
            loadout.equipped_slot = Some(0);
        }
        loadout
    }

    pub fn slots(&self) -> &[Option<i32>; TOOL_HOTBAR_SLOTS] {
        &self.slots
    }

    pub fn equipped_slot(&self) -> Option<usize> {
        self.equipped_slot.map(usize::from)
    }

    pub(crate) fn toggle_slot(&mut self, slot: u8) -> Option<i32> {
        let id = self.slots.get(usize::from(slot)).copied().flatten()?;
        if self.equipped_slot == Some(slot) {
            self.equipped_slot = None;
            Some(0)
        } else {
            self.equipped_slot = Some(slot);
            Some(id)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggling_keeps_the_gear_in_its_slot_and_rejects_empty_slots() {
        let mut loadout = ToolLoadout::from_avatar_tool(1007);
        assert_eq!(loadout.equipped_slot(), Some(0));
        assert_eq!(loadout.toggle_slot(1), None);
        assert_eq!(loadout.toggle_slot(u8::MAX), None);
        assert_eq!(loadout.equipped_slot(), Some(0));

        assert_eq!(loadout.toggle_slot(0), Some(0));
        assert_eq!(loadout.equipped_slot(), None);
        assert_eq!(loadout.slots()[0], Some(1007));
        assert_eq!(loadout.toggle_slot(0), Some(1007));
        assert_eq!(loadout.equipped_slot(), Some(0));
    }
}
