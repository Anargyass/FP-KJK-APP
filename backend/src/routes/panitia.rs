//! Route panitia. Fiturnya menyusul (B5); penjaganya sudah berlaku.

use crate::{
    auth::{
        guard::{Info, PANITIA, wajib_role},
        sesi::Sesi,
    },
    error::AppError,
};

pub async fn belum_ada(sesi: Sesi, info: Info) -> Result<(), AppError> {
    wajib_role(&sesi, info, &[PANITIA])?;
    Err(AppError::tidak_ditemukan())
}
