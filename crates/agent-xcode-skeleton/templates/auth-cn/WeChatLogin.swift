import Foundation

/// Signing in with WeChat, as the package and the shared screens see it: the edition that links
/// WeChat's SDK provides one (its `WeChatProvider`), every other none (`appWeChat` is nil). WeChat
/// answers a code, handed to the backend's `auth wechat`, which trades it with the AppSecret only
/// it holds (`agent-xcode help accounts`).
public protocol WeChatLogin: AuthProvider {
    /// Whether WeChat is on this device: where it is not, the sign-in screen offers no WeChat.
    @MainActor var isInstalled: Bool { get }
    /// Hands WeChat the URL it opened the app with, ending its sign-in; whether it was WeChat's.
    @MainActor func handle(_ url: URL) -> Bool
    /// Hands WeChat the Universal Link it opened the app with; whether it was WeChat's.
    @MainActor func handle(_ activity: NSUserActivity) -> Bool
}
