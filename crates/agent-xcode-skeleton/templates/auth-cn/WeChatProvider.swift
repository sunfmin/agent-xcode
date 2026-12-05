import Foundation
import {{Name}}Kit
#if os(iOS)
import UIKit
import WechatOpenSDK
#endif

/// Sign in with WeChat through its OpenSDK, the runtime's product `WechatOpenSDK`, which only this
/// edition's iOS app links: WeChat answers a code, handed to the backend's `auth wechat`, which
/// trades it with the AppSecret only the backend holds. The AppID and the Universal Link are the
/// Info.plist's `WeChatAppID` and `WeChatUniversalLink`, made from project.yml's `WECHAT_APP_ID`
/// and `WECHAT_LINK_HOST`. On the Mac, which WeChat's SDK does not support, it is never installed
/// (`agent-xcode help accounts`).
@MainActor
final class WeChatProvider: NSObject, WeChatLogin {
    nonisolated let name = "wechat"
    /// The sign-in waiting for WeChat's answer, and the state it was sent with.
    private var waiting: (state: String, continuation: CheckedContinuation<String, any Error>)?

    /// The edition's WeChat, registered once with the AppID and the Universal Link its Info.plist
    /// holds.
    static let configured = WeChatProvider(info: Bundle.main)

    private init(info: Bundle) {
        super.init()
        #if os(iOS)
        if let appID = info.object(forInfoDictionaryKey: "WeChatAppID") as? String,
            let link = info.object(forInfoDictionaryKey: "WeChatUniversalLink") as? String
        {
            WXApi.registerApp(appID, universalLink: link)
        }
        #endif
    }

    var isInstalled: Bool {
        #if os(iOS)
        WXApi.isWXAppInstalled()
        #else
        false
        #endif
    }

    func credential() async throws -> AuthCredential {
        #if os(iOS)
        let state = UUID().uuidString
        let code = try await withCheckedThrowingContinuation { continuation in
            waiting = (state, continuation)
            let request = SendAuthReq()
            request.scope = "snsapi_userinfo"
            request.state = state
            WXApi.send(request) { sent in
                Task { @MainActor in if !sent { self.answer(with: .failure(Refused())) } }
            }
        }
        return AuthCredential(provider: name, fields: ["code": code])
        #else
        throw Refused()
        #endif
    }

    func handle(_ url: URL) -> Bool {
        #if os(iOS)
        WXApi.handleOpen(url, delegate: self)
        #else
        false
        #endif
    }

    func handle(_ activity: NSUserActivity) -> Bool {
        #if os(iOS)
        WXApi.handleOpenUniversalLink(activity, delegate: self)
        #else
        false
        #endif
    }

    /// Ends the sign-in waiting, once.
    private func answer(with result: Result<String, any Error>) {
        waiting?.continuation.resume(with: result)
        waiting = nil
    }

    /// WeChat did not send the sign-in, or the user refused it.
    struct Refused: Error {}
}

#if os(iOS)
extension WeChatProvider: @MainActor WXApiDelegate {
    /// WeChat's answer to the sign-in: its code when `errCode` is 0 (`WXSuccess`) for the state sent.
    func onResp(_ response: BaseResp) {
        guard let response = response as? SendAuthResp, let waiting else { return }
        if response.errCode == 0, response.state == waiting.state, let code = response.code {
            answer(with: .success(code))
        } else {
            answer(with: .failure(Refused()))
        }
    }
}
#endif
