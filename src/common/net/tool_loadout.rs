use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const TOOL_HOTBAR_SLOTS: usize = 4;

#[derive(Component, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolLoadout {
    slots: Vec<Option<i32>>,
    names: Vec<Option<String>>,
    equipped_slot: Option<u32>,
}

impl ToolLoadout {
    pub fn from_avatar_tool(id: i32) -> Self {
        let mut loadout = Self::default();
        if id > 0 {
            loadout.slots.push(Some(id));
            loadout.names.push(None);
            loadout.equipped_slot = Some(0);
        }
        loadout
    }

    pub fn slots(&self) -> &[Option<i32>] {
        &self.slots
    }

    pub fn equipped_slot(&self) -> Option<usize> {
        self.equipped_slot.map(|slot| slot as usize)
    }

    pub(crate) fn add_tool(&mut self, id: i32, name: String) {
        if let Some(slot) = self.slots.iter().position(Option::is_none) {
            self.slots[slot] = Some(id);
            self.names[slot] = Some(name);
        } else {
            self.slots.push(Some(id));
            self.names.push(Some(name));
        }
    }

    pub(crate) fn remove_tool(&mut self, id: i32) {
        if let Some(slot) = self.slots.iter().position(|&item| item == Some(id)) {
            self.slots[slot] = None;
            self.names[slot] = None;
            if self.equipped_slot() == Some(slot) {
                self.equipped_slot = None;
            }
            while self.slots.last() == Some(&None) {
                self.slots.pop();
                self.names.pop();
            }
        }
    }

    pub(crate) fn rename_tool(&mut self, slot: usize, name: &str) {
        self.names[slot] = Some(name.to_owned());
    }

    pub(crate) fn equip(&mut self, id: Option<i32>) {
        self.equipped_slot = id.and_then(|id| self.slots.iter().position(|&item| item == Some(id))).map(|slot| slot as u32);
    }

    pub(crate) fn equipped_id(&self) -> Option<i32> {
        self.equipped_slot().and_then(|slot| self.slots[slot])
    }

    pub fn name(&self, slot: usize) -> Option<&str> {
        self.names.get(slot)?.as_deref()
    }

    pub(crate) fn toggle_slot(&mut self, slot: u32) -> Option<i32> {
        let id = self.slots.get(slot as usize).copied().flatten()?;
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
        assert_eq!(loadout.toggle_slot(u32::MAX), None);
        assert_eq!(loadout.equipped_slot(), Some(0));

        assert_eq!(loadout.toggle_slot(0), Some(0));
        assert_eq!(loadout.equipped_slot(), None);
        assert_eq!(loadout.slots()[0], Some(1007));
        assert_eq!(loadout.toggle_slot(0), Some(1007));
        assert_eq!(loadout.equipped_slot(), Some(0));
    }
}
