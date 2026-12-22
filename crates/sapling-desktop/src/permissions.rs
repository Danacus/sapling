//! The microphone permission on WebKitGTK, which has no prompt: it emits
//! `permission-request` and denies whatever the application leaves unanswered,
//! and neither wry nor Tauri answers it.
//!
//! Audio alone is allowed, a camera is denied, and everything else keeps
//! WebKitGTK's default.

use tauri::{Runtime, WebviewWindow};
use webkit2gtk::glib::prelude::Cast;
use webkit2gtk::{
    PermissionRequest, PermissionRequestExt, SettingsExt, UserMediaPermissionRequest,
    UserMediaPermissionRequestExt, WebViewExt,
};

/// What a `permission-request` is asking for, reduced to the facts the answer
/// turns on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// WebKitGTK asks once for everything the page wanted, so both flags may be
    /// set.
    UserMedia { audio: bool, video: bool },
    /// Any other permission this webview asks the application about.
    Other,
}

/// `Allow` and `Deny` answer the request; `Default` leaves it to WebKitGTK,
/// which denies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Allow,
    Deny,
    Default,
}

/// A microphone and nothing else. `audio` is a positive condition, so a request
/// naming no device is denied.
pub fn answer(request: Request) -> Answer {
    match request {
        Request::UserMedia {
            audio: true,
            video: false,
        } => Answer::Allow,
        Request::UserMedia { .. } => Answer::Deny,
        Request::Other => Answer::Default,
    }
}

/// Reads one `WebKitPermissionRequest` into the shape [`answer`] decides over.
fn classify(request: &PermissionRequest) -> Request {
    match request.downcast_ref::<UserMediaPermissionRequest>() {
        Some(media) => Request::UserMedia {
            audio: media.is_for_audio_device(),
            video: media.is_for_video_device(),
        },
        None => Request::Other,
    }
}

/// Puts [`answer`] on the window's webview, and turns on `enable-media-stream`,
/// without which `navigator.mediaDevices` does not exist.
pub fn connect<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    window.with_webview(|platform| {
        let view = platform.inner();
        if let Some(settings) = view.settings() {
            if !settings.enables_media_stream() {
                settings.set_enable_media_stream(true);
            }
        }
        view.connect_permission_request(|_, request| match answer(classify(request)) {
            Answer::Allow => {
                request.allow();
                true
            }
            Answer::Deny => {
                request.deny();
                true
            }
            Answer::Default => false,
        });
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_microphone_alone_is_allowed() {
        assert_eq!(
            answer(Request::UserMedia {
                audio: true,
                video: false
            }),
            Answer::Allow
        );
    }

    #[test]
    fn a_camera_is_denied() {
        assert_eq!(
            answer(Request::UserMedia {
                audio: false,
                video: true
            }),
            Answer::Deny
        );
    }

    #[test]
    fn a_camera_with_a_microphone_is_denied_as_a_whole() {
        assert_eq!(
            answer(Request::UserMedia {
                audio: true,
                video: true
            }),
            Answer::Deny
        );
    }

    /// Not a shape a page can really ask for, and denied on purpose: the rule
    /// is "audio was asked for", never "video was not".
    #[test]
    fn a_request_for_no_device_is_denied() {
        assert_eq!(
            answer(Request::UserMedia {
                audio: false,
                video: false
            }),
            Answer::Deny
        );
    }

    #[test]
    fn every_other_permission_keeps_webkits_own_answer() {
        assert_eq!(answer(Request::Other), Answer::Default);
    }
}
