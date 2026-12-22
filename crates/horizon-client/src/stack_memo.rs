//! A small table that keeps what was worked out from an item stack, for the next stack
//! of the same content (the API form for the mods' hooks, the component view of a weapon).
//!
//! A hit asks the same few questions about the same kit stacks over and over (players with the
//! same kit carry the same sword and armour). The answer is a function of the stack alone, so it is kept with a copy of the stack it was
//! made from and given back only for a stack that is the same in every field (the hash only picks the slot; the stack
//! is compared field by field, and enchantment lists also in their order, which `==` leaves out). One slot per hash
//! value, a newer stack replaces the one in its slot: the table never grows and never goes stale.
use horizon_items::items::ItemStack;
use std::hash::{Hash, Hasher};

/// The slots of a table.
const SLOTS: usize = 128;

/// A multiply-and-rotate hasher: the slot of a stack needs speed, not strength.
struct Fx(u64);

impl Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.write_u64(u64::from_le_bytes(word));
        }
    }
    fn write_u64(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    fn write_u32(&mut self, word: u32) {
        self.write_u64(u64::from(word));
    }
    fn write_u8(&mut self, word: u8) {
        self.write_u64(u64::from(word));
    }
    fn write_usize(&mut self, word: usize) {
        self.write_u64(word as u64);
    }
}

fn slot_of(stack: &ItemStack) -> usize {
    let mut hasher = Fx(0);
    stack.hash(&mut hasher);
    (hasher.finish() >> 32) as usize % SLOTS
}

/// Whether `kept` is the same stack as `stack` in every field a conversion of it can read. `==` on a stack takes two
/// enchantment lists of the same levels in a different order as equal (vanilla keeps them in a map), but a patch
/// built from the stack lists them in the stack's order, so the order is compared here too.
pub fn same_stack(kept: &ItemStack, stack: &ItemStack) -> bool {
    let default_selected = horizon_items::item_data::BundleSelected::default().0;
    let kept_selected = kept
        .data()
        .map_or(default_selected, |d| d.bundle_selected.0);
    let stack_selected = stack
        .data()
        .map_or(default_selected, |d| d.bundle_selected.0);
    kept == stack
        && kept_selected == stack_selected
        && match (kept.data(), stack.data()) {
            (Some(a), Some(b)) => {
                a.enchantments == b.enchantments && a.stored_enchantments == b.stored_enchantments
            }
            _ => true,
        }
}

/// What was worked out from stacks, one answer per hash slot.
pub struct StackMemo<V> {
    slots: Vec<Option<(ItemStack, V)>>,
}

impl<V: Clone> StackMemo<V> {
    pub const fn new() -> Self {
        Self { slots: Vec::new() }
    }

    /// The answer kept for a stack the same as `stack` that `accept` takes (a check on what else the answer
    /// depended on, such as an item's key in the registry).
    pub fn get(&self, stack: &ItemStack, accept: impl FnOnce(&V) -> bool) -> Option<V> {
        let (kept, value) = self.slots.get(slot_of(stack))?.as_ref()?;
        (same_stack(kept, stack) && accept(value)).then(|| value.clone())
    }

    /// Keeps `value` as the answer for `stack`, in place of what its slot held.
    pub fn put(&mut self, stack: &ItemStack, value: V) {
        if self.slots.is_empty() {
            self.slots.resize_with(SLOTS, || None);
        }
        self.slots[slot_of(stack)] = Some((stack.clone(), value));
    }
}

impl<V: Clone> Default for StackMemo<V> {
    fn default() -> Self {
        Self::new()
    }
}

/// What one strike worked out from the weapon it holds, kept for the length of the
/// strike (a [`StrikeScope`]) and given back only for a stack the same in every field ([`same_stack`]). A strike
/// asks for the combat view of the same held stack from its damage, its smash bonus and its damage type; the view
/// is a function of the stack and of the loaded item models, which cannot change inside one strike.
pub mod strike {
    use super::same_stack;
    use horizon_items::items::ItemStack;
    use std::cell::RefCell;

    struct Kept {
        /// A strike is running on this thread.
        active: bool,
        /// The stack asked about, and the answer built for it.
        stack: Option<(ItemStack, ItemStack)>,
    }

    thread_local! {
        static KEPT: RefCell<Kept> = const { RefCell::new(Kept { active: false, stack: None }) };
    }

    /// While it lives, [`kept`] and [`keep`] work on this thread. A scope inside a scope has a table of its own and
    /// gives the outer one back when it ends.
    pub struct StrikeScope(Option<(bool, Option<(ItemStack, ItemStack)>)>);

    impl StrikeScope {
        pub fn enter() -> Self {
            Self(Some(KEPT.with(|kept| {
                let mut kept = kept.borrow_mut();
                let before = (kept.active, kept.stack.take());
                kept.active = true;
                before
            })))
        }
    }

    impl Drop for StrikeScope {
        fn drop(&mut self) {
            if let Some((active, stack)) = self.0.take() {
                KEPT.with(|kept| {
                    let mut kept = kept.borrow_mut();
                    kept.active = active;
                    kept.stack = stack;
                });
            }
        }
    }

    /// The answer kept in this strike for a stack the same as `stack`.
    pub fn kept(stack: &ItemStack) -> Option<ItemStack> {
        KEPT.with(|kept| {
            let kept = kept.borrow();
            if !kept.active {
                return None;
            }
            let (from, answer) = kept.stack.as_ref()?;
            same_stack(from, stack).then(|| answer.clone())
        })
    }

    /// Keeps `answer` as the answer for `stack` for the rest of this strike (nothing outside a strike).
    pub fn keep(stack: &ItemStack, answer: &ItemStack) {
        KEPT.with(|kept| {
            let mut kept = kept.borrow_mut();
            if kept.active {
                kept.stack = Some((stack.clone(), answer.clone()));
            }
        });
    }
}

/// The combat view of a weapon (`Game::item_combat_stack`: its effective enchantments,
/// worked out through a JSON, NBT and decode round trip), kept from one strike to the next. The view is the stack
/// with its components replaced by the view's, and the components do not hold the damage (`ItemStack::damage` is a
/// field of its own), so the view of a worn stack is its own clone with the components of the view of the same stack
/// at damage 0: a sword that wears with every hit finds the view its last hit built. The view also reads the item
/// models' prototypes, so an answer is kept with the models it was built from and given back only for them.
pub mod combat {
    use super::StackMemo;
    use horizon_items::items::ItemStack;
    use std::cell::RefCell;
    use std::sync::Arc;

    /// What a view kept: the load generation of the item models it was built from (`ItemRenderer::generation`,
    /// new for every load), and the view's components.
    type Kept = (u64, Option<Arc<horizon_items::item_data::StackData>>);

    thread_local! {
        static KEPT: RefCell<StackMemo<Kept>> = const { RefCell::new(StackMemo::new()) };
    }

    /// The stack the view of `stack` is kept under: the same stack at damage 0.
    fn key(stack: &ItemStack) -> std::borrow::Cow<'_, ItemStack> {
        if stack.damage == 0 {
            std::borrow::Cow::Borrowed(stack)
        } else {
            let mut key = stack.clone();
            key.damage = 0;
            std::borrow::Cow::Owned(key)
        }
    }

    /// The view of `stack` kept for the models of load generation `models`: the stack with the kept view's
    /// components.
    pub fn kept(stack: &ItemStack, models: u64) -> Option<ItemStack> {
        let key = key(stack);
        let (_, extra) = KEPT.with(|kept| kept.borrow().get(&key, |(from, _)| *from == models))?;
        let mut view = stack.clone();
        view.extra = extra;
        Some(view)
    }

    /// Keeps `view`, the view of `stack` built with the models of load generation `models`.
    pub fn keep(stack: &ItemStack, models: u64, view: &ItemStack) {
        debug_assert!(
            view.item == stack.item && view.count == stack.count && view.damage == stack.damage,
            "a combat view changes only the components"
        );
        let key = key(stack);
        KEPT.with(|memo| memo.borrow_mut().put(&key, (models, view.extra.clone())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_render::{stack_view, stack_view_shared};
    use std::sync::Arc;

    fn stacks() -> Vec<ItemStack> {
        let mut out = vec![
            ItemStack::new("minecraft:stone", 1),
            ItemStack::new("minecraft:stone", 64),
        ];
        let mut sword = ItemStack::new("minecraft:diamond_sword", 1);
        out.push(sword.clone());
        sword.damage = 17;
        out.push(sword.clone());
        sword.data_mut().enchantments = vec![
            (Arc::from("minecraft:sharpness"), 5),
            (Arc::from("minecraft:looting"), 3),
        ];
        out.push(sword.clone());
        // The same levels in the other order: equal as vanilla's map, not as a patch.
        sword.data_mut().enchantments.reverse();
        out.push(sword.clone());
        let mut book = ItemStack::new("minecraft:enchanted_book", 1);
        book.data_mut().stored_enchantments = vec![(Arc::from("minecraft:mending"), 1)];
        out.push(book);
        out.push(
            ItemStack::new("minecraft:splash_potion", 1).with_potion("minecraft:strong_healing"),
        );
        out.push(
            ItemStack::new("minecraft:splash_potion", 3).with_potion("minecraft:strong_healing"),
        );
        out
    }

    /// A stack seen before answers as a stack never seen: the kept view is the view built, for every stack of a table
    /// (damage, count, enchantments in either order, a potion), asked repeatedly and in a mixed order.
    #[test]
    fn a_kept_view_is_the_view_built() {
        let stacks = stacks();
        for round in 0..3 {
            for s in stacks.iter().chain(stacks.iter().rev()) {
                let (kept, built) = (stack_view_shared(s), stack_view(s));
                assert_eq!(
                    (&kept.item, kept.count, &kept.patch, kept.bundle_selected),
                    (
                        &built.item,
                        built.count,
                        &built.patch,
                        built.bundle_selected
                    ),
                    "{s:?}, round {round}"
                );
            }
        }
    }

    /// The table gives an answer back only for a stack the same in every field, enchantment order included.
    #[test]
    fn a_memo_answers_for_the_same_stack_only() {
        let stacks = stacks();
        let mut memo: StackMemo<usize> = StackMemo::new();
        for (i, s) in stacks.iter().enumerate() {
            assert_eq!(memo.get(s, |_| true), None, "{i} is new");
            memo.put(s, i);
        }
        // The stack last put into each slot answers; every answer is for a stack the same as the asked one.
        for (i, s) in stacks.iter().enumerate() {
            if let Some(found) = memo.get(s, |_| true) {
                assert!(
                    same_stack(&stacks[found], s),
                    "{i} was answered with {found}"
                );
            }
        }
        // `accept` can refuse the kept answer.
        memo.put(&stacks[0], 7);
        assert_eq!(memo.get(&stacks[0], |&v| v == 7), Some(7));
        assert_eq!(memo.get(&stacks[0], |&v| v != 7), None);
        // Equal as a map, different as a patch: not the same stack here.
        let (a, b) = (&stacks[4], &stacks[5]);
        assert!(a == b && !same_stack(a, b));
    }

    /// A strike keeps the answer for the stack it asked about and for no other, nothing outside a scope, and a scope
    /// inside a scope neither sees nor spoils the outer one.
    #[test]
    fn a_strike_keeps_its_answer_for_the_same_stack_only() {
        use super::strike::{StrikeScope, keep, kept};
        let stacks = stacks();
        let (a, b) = (&stacks[2], &stacks[4]);
        // Outside a scope nothing is kept.
        keep(a, b);
        assert!(kept(a).is_none());
        {
            let _outer = StrikeScope::enter();
            assert!(kept(a).is_none(), "a new scope starts empty");
            keep(a, b);
            assert_eq!(kept(a).as_ref(), Some(b));
            assert!(
                kept(&stacks[3]).is_none(),
                "another damage is another stack"
            );
            // The same levels in the other order are not the same stack here.
            keep(&stacks[4], a);
            assert!(kept(&stacks[5]).is_none());
            keep(a, b);
            {
                let _inner = StrikeScope::enter();
                assert!(kept(a).is_none(), "the inner scope has a table of its own");
                keep(&stacks[0], &stacks[1]);
            }
            assert_eq!(
                kept(a).as_ref(),
                Some(b),
                "the outer scope's answer is back"
            );
        }
        assert!(kept(a).is_none(), "the scope's end clears it");
    }

    /// The view of a damaged sword: the view of the same sword at another damage, with its own damage; the view of
    /// another stack (other levels, other order, another item, another count), the view for other models (another
    /// load generation) is not given back.
    #[test]
    fn a_combat_view_is_kept_across_damage_for_the_same_models_only() {
        use super::combat::{keep, kept};
        let (models, other_models) = (11u64, 12u64);
        let mut sword = ItemStack::new("minecraft:diamond_sword", 1);
        sword.data_mut().enchantments = vec![
            (Arc::from("minecraft:sharpness"), 5),
            (Arc::from("minecraft:looting"), 3),
        ];
        sword.damage = 3;
        // A view as `item_combat_stack` makes one: the stack with other components.
        let mut view = sword.clone();
        view.data_mut().enchantments = vec![(Arc::from("minecraft:sharpness"), 5)];
        assert!(kept(&sword, models).is_none(), "nothing kept yet");
        keep(&sword, models, &view);
        assert!(same_stack(&kept(&sword, models).unwrap(), &view));
        // The sword wore: the view with the new damage.
        let mut worn = sword.clone();
        worn.damage = 4;
        let mut worn_view = view.clone();
        worn_view.damage = 4;
        let found = kept(&worn, models).unwrap();
        assert!(same_stack(&found, &worn_view) && found.damage == 4);
        let mut fresh = sword.clone();
        fresh.damage = 0;
        assert_eq!(kept(&fresh, models).map(|v| v.damage), Some(0));
        // Other models.
        assert!(kept(&worn, other_models).is_none());
        // Other levels, the same levels in another order, another item, another count.
        let mut other = sword.clone();
        other.data_mut().enchantments[0].1 = 4;
        assert!(kept(&other, models).is_none());
        let mut reordered = sword.clone();
        reordered.data_mut().enchantments.reverse();
        assert!(kept(&reordered, models).is_none());
        let mut axe = sword.clone();
        axe.item = Arc::from("minecraft:diamond_axe");
        assert!(kept(&axe, models).is_none());
        let mut two = sword.clone();
        two.count = 2;
        assert!(kept(&two, models).is_none());
        // Models loaded again (a new generation): the kept answer is not theirs.
        let models = 13u64;
        assert!(kept(&sword, models).is_none());
        assert!(kept(&axe, models).is_none());
    }
}
