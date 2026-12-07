// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

/// A small inventory used to exercise Cleave's diff view.
pub struct Inventory {
    items: BTreeMap<String, Item>,
    capacity: usize,
    reserved: usize,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub name: String,
    pub quantity: u32,
    pub price_cents: u64,
}

impl Inventory {
    pub fn new(capacity: usize) -> Self {
        Self {
            items: BTreeMap::new(),
            capacity,
            reserved: 0,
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

    pub fn reserve(&mut self, count: usize) {
        self.reserved += count;
    }

    pub fn total_value(&self) -> u64 {
        self.items
            .values()
            .map(|item| item.quantity as u64 * item.price_cents)
            .sum::<u64>()
    }
}
