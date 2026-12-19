//! The game's own interface art and the drawing kit built on it, shared by side-panels (the bars) and the
//! character screen: `art` reads the pieces from the player's game copy at run time (nothing of the game's is
//! stored in the repo), `draw` is the pixel canvas, scaler and bitmap-font text, `skin` the panel chrome.

pub mod art;
pub mod chain;
pub mod draw;
pub mod skin;
pub mod window;

/// Prefix of this crate's log lines.
pub(crate) const ID: &str = "game-art";
