use serde::{Deserialize, Serialize};

pub use crate::rate_limit::AppError;

#[derive(Debug, Deserialize)]
pub struct WebhookQueryParams {
    #[serde(default)]
    pub wait: bool,
    pub thread_id: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct WebhookPayload {
    pub content: Option<String>,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
    pub tts: Option<bool>,
    pub embeds: Option<Vec<Embed>>,
    pub allowed_mentions: Option<AllowedMentions>,
    pub components: Option<Vec<Component>>,
    pub files: Option<Vec<sonic_rs::Value>>,
    pub payload_json: Option<String>,
    pub attachments: Option<Vec<Attachment>>,
    pub flags: Option<u32>,
    pub thread_name: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Embed {
    pub title: Option<String>,
    #[serde(rename = "type")]
    pub embed_type: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    pub timestamp: Option<String>,
    pub color: Option<u32>,
    pub footer: Option<EmbedFooter>,
    pub image: Option<EmbedImage>,
    pub thumbnail: Option<EmbedThumbnail>,
    pub video: Option<EmbedVideo>,
    pub provider: Option<EmbedProvider>,
    pub author: Option<EmbedAuthor>,
    pub fields: Option<Vec<EmbedField>>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct EmbedFooter {
    pub text: String,
    pub icon_url: Option<String>,
    pub proxy_icon_url: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct EmbedImage {
    pub url: String,
    pub proxy_url: Option<String>,
    pub height: Option<u32>,
    pub width: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct EmbedThumbnail {
    pub url: String,
    pub proxy_url: Option<String>,
    pub height: Option<u32>,
    pub width: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct EmbedVideo {
    pub url: Option<String>,
    pub proxy_url: Option<String>,
    pub height: Option<u32>,
    pub width: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct EmbedProvider {
    pub name: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct EmbedAuthor {
    pub name: String,
    pub url: Option<String>,
    pub icon_url: Option<String>,
    pub proxy_icon_url: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct EmbedField {
    pub name: String,
    pub value: String,
    #[serde(default)]
    pub inline: bool,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct AllowedMentions {
    pub parse: Option<Vec<String>>,
    pub roles: Option<Vec<String>>,
    pub users: Option<Vec<String>>,
    pub replied_user: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Component {
    #[serde(rename = "type")]
    pub component_type: u8,
    pub components: Option<Vec<Component>>,
    pub style: Option<u8>,
    pub label: Option<String>,
    pub emoji: Option<Emoji>,
    pub custom_id: Option<String>,
    pub url: Option<String>,
    pub disabled: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Emoji {
    pub id: Option<String>,
    pub name: Option<String>,
    pub animated: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Attachment {
    pub id: Option<String>,
    pub filename: String,
    pub description: Option<String>,
    pub content_type: Option<String>,
    pub size: Option<u64>,
    pub url: Option<String>,
    pub proxy_url: Option<String>,
    pub height: Option<u32>,
    pub width: Option<u32>,
}

impl WebhookPayload {
    #[inline]
    pub fn validate(&self) -> Result<(), AppError> {
        if self.content.is_none() && self.embeds.is_none() && self.files.is_none() {
            return Err(AppError::InvalidPayload(
                "Must provide at least one of: content, embeds, or files".to_string(),
            ));
        }

        if let Some(ref content) = self.content {
            if content.len() > 2000 {
                return Err(AppError::InvalidPayload(
                    "Content must be 2000 characters or less".to_string(),
                ));
            }
        }

        if let Some(ref embeds) = self.embeds {
            if embeds.len() > 10 {
                return Err(AppError::InvalidPayload(
                    "Maximum of 10 embeds allowed".to_string(),
                ));
            }

            for embed in embeds {
                embed.validate()?;
            }
        }

        Ok(())
    }
}

impl Embed {
    #[inline]
    pub fn validate(&self) -> Result<(), AppError> {
        if let Some(ref title) = self.title {
            if title.len() > 256 {
                return Err(AppError::InvalidPayload(
                    "Embed title must be 256 characters or less".to_string(),
                ));
            }
        }

        if let Some(ref description) = self.description {
            if description.len() > 4096 {
                return Err(AppError::InvalidPayload(
                    "Embed description must be 4096 characters or less".to_string(),
                ));
            }
        }

        if let Some(ref fields) = self.fields {
            if fields.len() > 25 {
                return Err(AppError::InvalidPayload(
                    "Maximum of 25 fields allowed per embed".to_string(),
                ));
            }

            for field in fields {
                if field.name.len() > 256 {
                    return Err(AppError::InvalidPayload(
                        "Field name must be 256 characters or less".to_string(),
                    ));
                }
                if field.value.len() > 1024 {
                    return Err(AppError::InvalidPayload(
                        "Field value must be 1024 characters or less".to_string(),
                    ));
                }
            }
        }

        if let Some(ref footer) = self.footer {
            if footer.text.len() > 2048 {
                return Err(AppError::InvalidPayload(
                    "Footer text must be 2048 characters or less".to_string(),
                ));
            }
        }

        if let Some(ref author) = self.author {
            if author.name.len() > 256 {
                return Err(AppError::InvalidPayload(
                    "Author name must be 256 characters or less".to_string(),
                ));
            }
        }

        Ok(())
    }
}
