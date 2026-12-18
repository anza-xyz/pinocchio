mod account;
mod account_state;
mod mint;
mod multisig;

use crate::TokenProgram;
pub use account_state::AccountState;

// Re-export the state types with the `TokenProgram` type parameter filled in
// to support both the SPL Token and SPL Token-2022 programs.

pub type Account = account::Account<TokenProgram>;

pub type Mint = mint::Mint<TokenProgram>;

pub type Multisig = multisig::Multisig<TokenProgram>;
