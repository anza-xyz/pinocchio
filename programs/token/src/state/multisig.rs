use {
    crate::{instructions::initialize_multisig::MAX_MULTISIG_SIGNERS, TokenInterface},
    core::{marker::PhantomData, mem::size_of},
    solana_account_view::{AccountView, Ref},
    solana_address::Address,
    solana_program_error::ProgramError,
};

/// Multisignature data.
#[repr(C)]
pub struct Multisig<Program: TokenInterface> {
    /// Number of signers required
    m: u8,
    /// Number of valid signers
    n: u8,
    /// Is `true` if this structure has been initialized
    is_initialized: u8,
    /// Signer public keys
    signers: [Address; MAX_MULTISIG_SIGNERS],
    /// Phantom data for the program.
    _program: PhantomData<Program>,
}

impl<Program: TokenInterface> Multisig<Program> {
    /// The length of the `Multisig` account data.
    pub const LEN: usize = size_of::<Multisig<Program>>();

    /// Return a `Multisig` from the given account view.
    ///
    /// This method performs owner and length validation on `AccountView`, safe
    /// borrowing the account data.
    #[inline]
    pub fn from_account_view(
        account_view: &AccountView,
    ) -> Result<Ref<'_, Multisig<Program>>, ProgramError> {
        if !Program::is_valid_owner(account_view) {
            return Err(ProgramError::IncorrectProgramId);
        }

        if account_view.data_len() != Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }

        Ok(Ref::map(account_view.try_borrow()?, |data| unsafe {
            Self::from_bytes_unchecked(data)
        }))
    }

    /// Return a `Multisig` from the given account view.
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

        if account_view.data_len() != Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }

        Ok(Self::from_bytes_unchecked(account_view.borrow_unchecked()))
    }

    /// Return an `Multisig` from the given bytes.
    #[inline(always)]
    pub fn from_bytes(bytes: &[u8]) -> Result<&Self, ProgramError> {
        if bytes.len() != Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }
        // SAFETY: The validation above ensures that the bytes are a valid
        // representation of an `Multisig`.
        Ok(unsafe { Self::from_bytes_unchecked(bytes) })
    }

    /// Return a `Multisig` from the given bytes.
    ///
    /// # Safety
    ///
    /// The caller must ensure that `bytes` contains a valid representation of
    /// `Multisig`, and it has the correct length to be interpreted as an
    /// instance of `Multisig`.
    #[inline(always)]
    pub unsafe fn from_bytes_unchecked(bytes: &[u8]) -> &Self {
        &*(bytes.as_ptr() as *const Multisig<Program>)
    }

    /// Number of signers required to validate the `Multisig` signature.
    #[inline(always)]
    pub const fn required_signers(&self) -> u8 {
        self.m
    }

    /// Number of signer addresses present on the `Multisig`.
    #[inline(always)]
    pub const fn signers_len(&self) -> usize {
        self.n as usize
    }

    /// Return the signer addresses of the `Multisig`.
    #[inline(always)]
    pub fn signers(&self) -> &[Address] {
        // SAFETY: `self.signers` is an array of `Address` with a fixed size of
        // `MAX_MULTISIG_SIGNERS`; `self.signers_len` is always `<=
        // MAX_MULTISIG_SIGNERS` and indicates how many of these signers are
        // valid.
        unsafe { self.signers.get_unchecked(..self.signers_len()) }
    }

    /// Check whether the multisig is initialized or not.
    //
    // It will return a boolean value indicating whether [`self.is_initialized`]
    // is different than `0` or not.
    #[inline(always)]
    pub fn is_initialized(&self) -> bool {
        self.is_initialized != 0
    }
}
