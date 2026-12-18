use {
    crate::TokenInterface,
    core::marker::PhantomData,
    solana_account_view::{AccountView, Ref},
    solana_address::Address,
    solana_program_error::ProgramError,
};

/// Mint data.
#[repr(C)]
pub struct Mint<Program: TokenInterface> {
    /// Indicates whether the mint authority is present or not.
    mint_authority_flag: [u8; 4],

    /// Optional authority used to mint new tokens. The mint authority may only
    /// be provided during mint creation. If no mint authority is present
    /// then the mint has a fixed supply and no further tokens may be
    /// minted.
    mint_authority: Address,

    /// Total supply of tokens.
    supply: [u8; 8],

    /// Number of base 10 digits to the right of the decimal place.
    decimals: u8,

    /// Is `true` if this structure has been initialized.
    is_initialized: u8,

    /// Indicates whether the freeze authority is present or not.
    freeze_authority_flag: [u8; 4],

    /// Optional authority to freeze token accounts.
    freeze_authority: Address,

    /// Phantom data for the program.
    _program: PhantomData<Program>,
}

impl<Program: TokenInterface> Mint<Program> {
    /// The length of the `Mint` account data.
    pub const LEN: usize = core::mem::size_of::<Mint<Program>>();

    /// Return a `Mint` from the given account view.
    ///
    /// This method performs owner and length validation on `AccountView`, safe
    /// borrowing the account data.
    #[inline]
    pub fn from_account_view(
        account_view: &AccountView,
    ) -> Result<Ref<'_, Mint<Program>>, ProgramError> {
        if !Program::is_valid_owner(account_view) {
            return Err(ProgramError::IncorrectProgramId);
        }

        // Explicitly using a check borrow before the unsafe data borrow to
        // ensure that the account is not mutably borrowed. This avoids creating
        // a `Ref` when the account might fail validation; at the same time, the
        // compiler can optimize away the check borrow in `try_borrow`, so there
        // is no penalty for the sucess path.
        account_view.check_borrow()?;
        // SAFETY: The borrow check rules out a mutable borrow.
        Program::validate_mint_data(unsafe { account_view.borrow_unchecked() })?;

        Ok(Ref::map(account_view.try_borrow()?, |data| unsafe {
            Self::from_bytes_unchecked(data)
        }))
    }

    /// Return a `Mint` from the given account view.
    ///
    /// This method performs owner and length validation on `AccountView`, but
    /// does not perform the borrow check.
    ///
    /// # Safety
    ///
    /// The caller must ensure that it is safe to borrow the account data (e.g.,
    /// there are no mutable borrows of the account data).
    #[inline]
    pub unsafe fn from_account_view_unchecked(
        account_view: &AccountView,
    ) -> Result<&Self, ProgramError> {
        if !Program::is_valid_owner(account_view) {
            return Err(ProgramError::IncorrectProgramId);
        }

        let account_data = account_view.borrow_unchecked();
        Program::validate_mint_data(account_data)?;

        Ok(Self::from_bytes_unchecked(account_data))
    }

    /// Return an `Mint` from the given bytes.
    #[inline(always)]
    pub fn from_bytes(bytes: &[u8]) -> Result<&Self, ProgramError> {
        Program::validate_mint_data(bytes)?;
        // SAFETY: The validation above ensures that the bytes are a valid
        // representation of an `Mint`.
        Ok(unsafe { Self::from_bytes_unchecked(bytes) })
    }

    /// Return a `Mint` from the given bytes.
    ///
    /// # Safety
    ///
    /// The caller must ensure that `bytes` contains a valid representation of
    /// `Mint`, and it is properly aligned to be interpreted as an instance
    /// of `Mint`. At the moment `Mint` has an alignment of 1 byte.
    /// This method does not perform a length validation.
    #[inline(always)]
    pub unsafe fn from_bytes_unchecked(bytes: &[u8]) -> &Self {
        &*(bytes.as_ptr() as *const Mint<Program>)
    }

    #[inline(always)]
    pub fn has_mint_authority(&self) -> bool {
        self.mint_authority_flag[0] == 1
    }

    pub fn mint_authority(&self) -> Option<&Address> {
        if self.has_mint_authority() {
            Some(self.mint_authority_unchecked())
        } else {
            None
        }
    }

    /// Return the mint authority.
    ///
    /// This method should be used when the caller knows that the mint will have
    /// a mint authority set since it skips the `Option` check.
    #[inline(always)]
    pub fn mint_authority_unchecked(&self) -> &Address {
        &self.mint_authority
    }

    pub fn supply(&self) -> u64 {
        u64::from_le_bytes(self.supply)
    }

    pub fn decimals(&self) -> u8 {
        self.decimals
    }

    pub fn is_initialized(&self) -> bool {
        self.is_initialized == 1
    }

    #[inline(always)]
    pub fn has_freeze_authority(&self) -> bool {
        self.freeze_authority_flag[0] == 1
    }

    pub fn freeze_authority(&self) -> Option<&Address> {
        if self.has_freeze_authority() {
            Some(self.freeze_authority_unchecked())
        } else {
            None
        }
    }

    /// Return the freeze authority.
    ///
    /// This method should be used when the caller knows that the mint will have
    /// a freeze authority set since it skips the `Option` check.
    #[inline(always)]
    pub fn freeze_authority_unchecked(&self) -> &Address {
        &self.freeze_authority
    }
}
