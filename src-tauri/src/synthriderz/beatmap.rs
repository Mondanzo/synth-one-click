use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Beatmap {
    id: usize,
    hash: String,
    title: String,
    artist: String,
    mapper: String,
    duration: String,
    difficulties: u8,
    description: Option<String>,
    youtube_url: Option<String>,
    filename: String,
    filename_original: String,
    cover_version: u8,
    play_count: usize,
    play_count_daily: usize,
    download_count: usize,
    upvote_count: usize,
    downvote_count: usize,
    vote_diff: usize,
    score: f32,
    rating: f32,
    published: bool,
    production_mode: bool,
    beat_saber_convert: bool,
    explicit: bool,
    ost: bool,
    published_at: usize,
    created_at: usize,
    updated_at: usize,
    version: u8,
    download_url: String,
    cover_url: String,
    preview_url: String,
    video_url: String
}