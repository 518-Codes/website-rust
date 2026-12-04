use laravel::model::{MorphTo, MorphType, create, model, morph};
use sha2::{Digest, Sha256};

use super::{LocalDateTime, User};
use crate::config::sanctum::Sanctum;

/// The models a token can authenticate, stored in `tokenable_type` by their PHP class names.
#[morph]
pub enum Tokenable {
    User(User),
}

/// A Sanctum personal access token from the PHP app's `personal_access_tokens` table.
///
/// Clients send `Authorization: Bearer {id}|{plain}`, and the table keeps the SHA-256 of the plain
/// part in `token`, so tokens the PHP app issued keep working.
#[model]
pub struct PersonalAccessToken {
    pub id: u64,
    pub tokenable_type: MorphType<Tokenable>,
    pub tokenable_id: u64,
    pub name: String,
    #[serde(skip)]
    pub token: String,
    /// A JSON array such as `["*"]`.
    pub abilities: Option<String>,
    pub last_used_at: Option<LocalDateTime>,
    pub expires_at: Option<LocalDateTime>,
    pub created_at: LocalDateTime,
    pub updated_at: LocalDateTime,

    #[morph_to]
    pub tokenable: MorphTo<Tokenable>,
}

impl PersonalAccessToken {
    /// Sanctum's `createToken`: a token with every ability and no expiry, as
    /// `{id}|{prefix}{40 random letters and digits}{their CRC32}`. Only its hash is stored, so the
    /// returned plain text is the only copy.
    pub async fn issue(user: &User, name: &str) -> laravel::Result<String> {
        let entropy = laravel::str::random(40);
        let checksum = crc::Crc::<u32>::new(&crc::CRC_32_ISO_HDLC).checksum(entropy.as_bytes());
        let prefix = laravel::config().section::<Sanctum>().token_prefix.clone();
        let plain = format!("{prefix}{entropy}{checksum:08x}");

        let token = create!(PersonalAccessToken {
            tokenable: user,
            name,
            token: hash(&plain),
            abilities: r#"["*"]"#,
        })
        .await?;

        Ok(format!("{}|{plain}", token.id))
    }

    /// Finds the token a bearer value names, as Sanctum's `findToken` does: by ID and hash for
    /// `{id}|{plain}`, or by hash alone for a value without an ID. Expiry is the caller's check.
    pub async fn find_by_bearer(bearer: &str) -> laravel::Result<Option<Self>> {
        let Some((id, plain)) = bearer.split_once('|') else {
            return Self::first_where(Self::token.eq(hash(bearer))).await;
        };
        // Sanctum ignores `{id}|{plain}` unless the ID is all digits and the plain text isn't empty.
        if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) || plain.is_empty() {
            return Ok(None);
        }
        let Ok(id) = id.parse::<u64>() else {
            return Ok(None);
        };
        let token = Self::find(id).await?;
        Ok(token.filter(|token| {
            use subtle::ConstantTimeEq as _;
            bool::from(token.token.as_bytes().ct_eq(hash(plain).as_bytes()))
        }))
    }

    /// Whether `expires_at` has passed. Sanctum still accepts a token in its expiry second.
    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|expires_at| expires_at.timestamp() < laravel::now().timestamp())
    }
}

fn hash(plain: &str) -> String {
    hex::encode(Sha256::digest(plain.as_bytes()))
}
