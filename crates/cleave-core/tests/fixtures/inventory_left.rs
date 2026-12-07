// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;

/// A small inventory used to exercise Cleave's diff view.
pub struct Inventory {
    items: HashMap<String, Item>,
    capacity: usize,
}

pub struct Item {
    pub name: String,
    pub quantity: u32,
    pub price_cents: u64,
}

impl Inventory {
    pub fn new(capacity: usize) -> Self {
        Self {
            items: HashMap::new(),
            capacity,
        }
    }

    pub fn add(&mut self, name: &str, quantity: u32, price_cents: u64) -> bool {
        if self.items.len() >= self.capacity {
            return false;
        }
        self.items.insert(
            name.to_string(),
            Item {
                name: name.to_string(),
                quantity,
                price_cents,
            },
        );
        true
    }

    pub fn total_value(&self) -> u64 {
        self.items
            .values()
            .map(|item| item.quantity as u64 * item.price_cents)
            .sum()
    }
}
