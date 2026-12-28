mod common;

mod admin;
mod album_membership;
mod albums;
mod appearance;
mod assets;
mod auth_logout;
mod auth_oauth;
mod auth_setup;
mod capture_time;
mod client_log;
mod copies;
mod cross_user_isolation;
mod csrf;
mod debug;
#[cfg(feature = "ml")]
mod denoise;
#[cfg(feature = "ml")]
mod denoise_export;
#[cfg(feature = "ml")]
mod denoise_report;
#[cfg(feature = "ml")]
mod denoise_revision;
mod edits;
mod edits_history;
mod export;
mod export_conflict;
mod export_conflict_jobs;
mod export_conflict_replace;
mod export_conflict_resume;
mod export_immich;
mod export_job_retry;
mod export_outputs;
mod export_presets;
mod export_replace;
mod export_stacking;
mod export_variants;
mod export_variants_immich;
mod faces;
mod folders;
mod frame_cache_isolation;
mod frame_single_flight;
mod frame_warm;
mod hdr_files;
mod hdr_views;
mod health;
mod immich_capabilities;
mod import_job;
mod import_library;
mod imports;
mod input_validation;
mod jobs;
mod jobs_lifecycle;
mod jobs_retry;
mod lens_profile;
mod libraries;
mod logging;
mod login_rate_limit;
mod map;
mod middleware;
#[cfg(feature = "ml")]
mod models;
#[cfg(feature = "ml")]
mod models_install;
mod orphan_sweep;
#[cfg(feature = "ml")]
mod parts_masks;
mod people;
#[cfg(feature = "ml")]
mod people_masks;
mod places;
mod playback;
mod preferences;
mod preset_apply;
mod presets;
mod preview;
mod rasters;
mod request_timeout;
mod saved_views;
mod search;
mod search_browsable;
mod search_local_taken;
mod search_months;
mod search_photo_clock;
mod search_window;
mod sessions;
mod setup_oauth;
mod snapshots;
mod source;
mod static_files;
mod tag_membership;
mod tags;
mod trash;
mod users;
mod video_develop;
mod watermarks;
