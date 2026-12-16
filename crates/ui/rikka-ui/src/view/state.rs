use std::any::{Any, TypeId, type_name};
use std::cell::RefCell;
use std::hash::Hash;
use std::rc::Rc;

use crate::view::observe::log;
use crate::view::{Element, Share, View, hash_of};

pub use rikka_ui_macros::State;

pub trait State: Any {
    fn holds(&self, target: TypeId) -> usize;

    fn reach(&mut self, target: TypeId) -> Option<StateRef<'_>>;

    fn has_plain(&self) -> bool {
        true
    }

    fn as_shared(&self) -> Option<&dyn Share> {
        None
    }

    fn as_shared_mut(&mut self) -> Option<&mut dyn Share> {
        None
    }
}

#[doc(hidden)]
pub struct StateRef<'a> {
    value: &'a mut dyn Any,
    plain: bool,
    logs: Option<u64>,
}

impl<'a> StateRef<'a> {
    pub fn new(value: &'a mut dyn Any, plain: bool) -> StateRef<'a> {
        StateRef {
            value,
            plain,
            logs: None,
        }
    }

    pub(crate) fn logging(self, key: u64) -> StateRef<'a> {
        StateRef {
            logs: Some(key),
            ..self
        }
    }
}

impl std::fmt::Debug for StateRef<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StateRef")
            .field("plain", &self.plain)
            .field("logs", &self.logs)
            .finish_non_exhaustive()
    }
}

impl State for () {
    fn holds(&self, target: TypeId) -> usize {
        usize::from(TypeId::of::<Self>() == target)
    }

    fn reach(&mut self, target: TypeId) -> Option<StateRef<'_>> {
        (TypeId::of::<Self>() == target).then(|| StateRef::new(self, false))
    }

    fn has_plain(&self) -> bool {
        false
    }
}

impl<T: State> State for Option<T> {
    fn holds(&self, target: TypeId) -> usize {
        usize::from(TypeId::of::<Self>() == target)
            + self.as_ref().map_or(0, |inner| inner.holds(target))
    }

    fn reach(&mut self, target: TypeId) -> Option<StateRef<'_>> {
        if TypeId::of::<Self>() == target {
            return Some(StateRef::new(self, true));
        }
        self.as_mut()?.reach(target)
    }
}

impl<T: State> State for Vec<T> {
    fn holds(&self, target: TypeId) -> usize {
        usize::from(TypeId::of::<Self>() == target)
            + self.iter().map(|item| item.holds(target)).sum::<usize>()
    }

    fn reach(&mut self, target: TypeId) -> Option<StateRef<'_>> {
        if TypeId::of::<Self>() == target {
            return Some(StateRef::new(self, true));
        }
        self.iter_mut().find_map(|item| item.reach(target))
    }

    fn has_plain(&self) -> bool {
        self.iter().any(State::has_plain)
    }
}

impl<T: State + ?Sized> State for Box<T> {
    fn holds(&self, target: TypeId) -> usize {
        usize::from(TypeId::of::<Self>() == target) + (**self).holds(target)
    }

    fn reach(&mut self, target: TypeId) -> Option<StateRef<'_>> {
        if TypeId::of::<Self>() == target {
            let plain = (**self).has_plain();
            return Some(StateRef::new(self, plain));
        }
        (**self).reach(target)
    }

    fn has_plain(&self) -> bool {
        (**self).has_plain()
    }

    fn as_shared(&self) -> Option<&dyn Share> {
        (**self).as_shared()
    }

    fn as_shared_mut(&mut self) -> Option<&mut dyn Share> {
        (**self).as_shared_mut()
    }
}

type Lens = dyn Fn(&mut dyn Any) -> Option<&mut dyn State>;

struct ScopeKey {
    hash: u64,
    value: Rc<dyn Any>,
}

pub(crate) struct Scoped {
    parent: TypeId,
    parent_name: &'static str,
    lens_at: usize,
    key: Option<ScopeKey>,
    lens: Box<Lens>,
}

impl Scoped {
    pub(crate) fn same(&self, other: &Scoped) -> bool {
        self.parent == other.parent
            && self.lens_at == other.lens_at
            && self.key.as_ref().map(|key| key.hash) == other.key.as_ref().map(|key| key.hash)
    }
}

pub(crate) fn keyed_within(key: u64, chain: &Chain) -> u64 {
    chain
        .iter()
        .filter_map(|scoped| scoped.key.as_ref())
        .fold(key, |key, scope| hash_of((key, scope.hash)))
}

thread_local! {
    static AMBIENT: RefCell<Vec<Rc<Scoped>>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn within<R>(chain: &Chain, body: impl FnOnce() -> R) -> R {
    let enclosing = AMBIENT.with(|ambient| ambient.replace(chain.to_vec()));
    let result = body();
    AMBIENT.with(|ambient| ambient.replace(enclosing));
    result
}

pub fn scope_key<K: Copy + 'static>() -> Option<K> {
    AMBIENT.with(|ambient| {
        ambient.borrow().iter().rev().find_map(|scoped| {
            scoped
                .key
                .as_ref()
                .and_then(|key| key.value.downcast_ref::<K>().copied())
        })
    })
}

impl std::fmt::Debug for Scoped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scoped")
            .field("parent", &self.parent_name)
            .finish_non_exhaustive()
    }
}

pub fn scope<P, C, V>(lens: fn(&mut P) -> &mut C, content: V) -> Element
where
    P: 'static,
    C: State,
    V: View,
{
    let scoped = Scoped {
        parent: TypeId::of::<P>(),
        parent_name: type_name::<P>(),
        lens_at: lens as *const () as usize,
        key: None,
        lens: Box::new(move |parent: &mut dyn Any| -> Option<&mut dyn State> {
            Some(lens(
                parent
                    .downcast_mut::<P>()
                    .expect("scope lens called with wrong parent type"),
            ))
        }),
    };
    content.build().scoped(Rc::new(scoped))
}

pub fn scope_keyed<P, K, C, V>(key: K, lens: fn(&mut P, K) -> Option<&mut C>, content: V) -> Element
where
    P: 'static,
    K: Copy + Hash + 'static,
    C: State,
    V: View,
{
    content.build().scoped(Rc::new(keyed_scope(key, lens)))
}

pub(crate) fn keyed_scope<P, K, C>(key: K, lens: fn(&mut P, K) -> Option<&mut C>) -> Scoped
where
    P: 'static,
    K: Copy + Hash + 'static,
    C: State,
{
    Scoped {
        parent: TypeId::of::<P>(),
        parent_name: type_name::<P>(),
        lens_at: lens as *const () as usize,
        key: Some(ScopeKey {
            hash: hash_of((TypeId::of::<K>(), key)),
            value: Rc::new(key),
        }),
        lens: Box::new(move |parent: &mut dyn Any| -> Option<&mut dyn State> {
            lens(
                parent
                    .downcast_mut::<P>()
                    .expect("scope lens called with wrong parent type"),
                key,
            )
            .map(|child| child as &mut dyn State)
        }),
    }
}

pub(crate) type Chain = [Rc<Scoped>];

pub struct StateAccess<'a> {
    root: &'a mut dyn State,
    chain: &'a Chain,
}

impl std::fmt::Debug for StateAccess<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StateAccess")
            .field("scopes", &self.chain.len())
            .finish_non_exhaustive()
    }
}

impl<'a> StateAccess<'a> {
    pub(crate) fn new(root: &'a mut dyn State, chain: &'a Chain) -> Self {
        Self { root, chain }
    }

    pub(crate) fn chain(&self) -> &'a Chain {
        self.chain
    }

    pub fn get<T: 'static>(&mut self) -> Option<&mut T> {
        let reached = self.locate::<T>()?;
        if reached.plain {
            crate::task::plain();
        }
        if let Some(key) = reached.logs {
            log::changed(key);
        }
        reached.value.downcast_mut::<T>()
    }

    pub(crate) fn find<T: 'static>(&mut self) -> Option<&T> {
        let _quiet = log::Quiet::enter();
        let reached = self.locate::<T>()?;
        reached.value.downcast_ref::<T>()
    }

    fn locate<T: 'static>(&mut self) -> Option<StateRef<'_>> {
        let target = TypeId::of::<T>();
        for depth in (0..=self.chain.len()).rev() {
            let matches = match level(&mut *self.root, self.chain, depth) {
                Level::Reached(state) => state.holds(target),
                Level::Gone => return None,
                Level::Unreachable => 0,
            };
            if matches == 0 {
                continue;
            }
            if matches > 1 {
                ambiguous::<T>(matches);
            }
            return match level(&mut *self.root, self.chain, depth) {
                Level::Reached(state) => state.reach(target),
                Level::Gone | Level::Unreachable => None,
            };
        }
        unreachable_target::<T>();
        None
    }
}

pub(crate) fn rooted(root: &mut dyn State, outer: &Chain, scoped: Rc<Scoped>) -> Vec<Rc<Scoped>> {
    let depth = (0..=outer.len())
        .rev()
        .find(|&depth| match level(&mut *root, outer, depth) {
            Level::Reached(state) => state.holds(scoped.parent) > 0,
            Level::Gone | Level::Unreachable => false,
        })
        .unwrap_or(0);
    let mut chain = outer[..depth].to_vec();
    chain.push(scoped);
    chain
}

enum Level<'s> {
    Reached(&'s mut dyn State),
    Gone,
    Unreachable,
}

pub(crate) fn is_gone(root: &mut dyn State, chain: &Chain) -> bool {
    matches!(level(root, chain, chain.len()), Level::Gone)
}

fn level<'s>(root: &'s mut dyn State, chain: &Chain, depth: usize) -> Level<'s> {
    let mut current = root;
    for scoped in &chain[..depth] {
        if current.holds(scoped.parent) == 0 {
            unreachable_scope(scoped);
            return Level::Unreachable;
        }
        let Some(parent) = current.reach(scoped.parent) else {
            return Level::Unreachable;
        };
        match (scoped.lens)(parent.value) {
            Some(child) => current = child,
            None => return Level::Gone,
        }
    }
    Level::Reached(current)
}

fn ambiguous<T>(matches: usize) {
    let message = format!(
        "{matches} places hold a {}; wrap the view that acts on it in `scope` to say which",
        type_name::<T>()
    );
    if cfg!(debug_assertions) {
        panic!("{message}");
    }
    tracing::error!("{message}");
}

fn unreachable_target<T>() {
    let message = format!(
        "nothing in this window's state holds a {}; derive `State` on the struct that owns it \
         and mark nested states with `#[state]`",
        type_name::<T>()
    );
    if cfg!(debug_assertions) {
        panic!("{message}");
    }
    tracing::error!("{message}");
}

fn unreachable_scope(scoped: &Scoped) {
    let message = format!(
        "a scope expects a {} around it, and nothing holds one",
        scoped.parent_name
    );
    if cfg!(debug_assertions) {
        panic!("{message}");
    }
    tracing::error!("{message}");
}
