use std::error::Error;
use std::fmt;
use std::sync::Arc;

pub use game::Strategy;

/// Shared inputs available while constructing a strategy.
#[derive(Clone, Debug)]
pub struct StrategyContext {
    pub words: Arc<[String]>,
}

impl StrategyContext {
    pub fn new(words: impl Into<Arc<[String]>>) -> Self {
        Self {
            words: words.into(),
        }
    }
}

pub type StrategyFactory = fn(&StrategyContext) -> Box<dyn Strategy>;

/// Supplies the named strategies available to a client. Applications can
/// provide strategies from a separate crate without linking them into this
/// workspace.
pub trait StrategyProvider {
    fn names(&self) -> &[&str];
    fn create(
        &self,
        name: &str,
        context: &StrategyContext,
    ) -> Result<Box<dyn Strategy>, UnknownStrategy>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct EmptyProvider;

impl StrategyProvider for EmptyProvider {
    fn names(&self) -> &[&str] {
        &[]
    }
    fn create(
        &self,
        name: &str,
        _context: &StrategyContext,
    ) -> Result<Box<dyn Strategy>, UnknownStrategy> {
        Err(UnknownStrategy {
            name: name.to_owned(),
        })
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SimpleProvider;

impl StrategyProvider for SimpleProvider {
    fn names(&self) -> &[&str] {
        &["simple"]
    }

    fn create(
        &self,
        name: &str,
        _context: &StrategyContext,
    ) -> Result<Box<dyn Strategy>, UnknownStrategy> {
        match name {
            "simple" => Ok(Box::new(game::SimpleStrategy)),
            _ => Err(UnknownStrategy {
                name: name.to_owned(),
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownStrategy {
    pub name: String,
}

impl fmt::Display for UnknownStrategy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown strategy `{}`", self.name)
    }
}

impl Error for UnknownStrategy {}

/// Define a static name-to-factory table for the strategies linked by a client.
///
/// Names are explicit command-line identifiers; factories receive the shared
/// construction context and return an owned strategy instance.
#[macro_export]
macro_rules! register_strategies {
    ($($name:literal => $factory:path),* $(,)?) => {
        pub const ALL: &[&str] = &[$($name),*];

        pub fn create(
            name: &str,
            context: &$crate::StrategyContext,
        ) -> Result<Box<dyn $crate::Strategy>, $crate::UnknownStrategy> {
            match name {
                $($name => Ok($factory(context)),)*
                _ => Err($crate::UnknownStrategy { name: name.to_owned() }),
            }
        }
    };
}
