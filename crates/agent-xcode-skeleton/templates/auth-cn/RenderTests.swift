import AgentXcodeRenderTesting
import Foundation
import Synchronization
import SwiftUI
import Testing
import {{Name}}Kit

#if os(iOS)
@testable import {{Name}}
#else
@testable import {{Name}}Mac
#endif

/// WeChat installed, as a test has it, signing in with a code.
struct InstalledWeChat: WeChatLogin {
    let name = "wechat"
    var isInstalled: Bool { true }
    func credential() async throws -> AuthCredential { AuthCredential(provider: name, fields: ["code": "wx-code"]) }
    func handle(_ url: URL) -> Bool { false }
    func handle(_ activity: NSUserActivity) -> Bool { false }
}

/// A number and a code, typed as the user would.
let typedNumber = "13800000000"
let typedCode = "123456"

/// A clock that stands still, so the wait before another code is drawn the same on every run
/// (`agent-xcode help render`, "The same picture every run").
let stopped: @Sendable () -> Date = { Date(timeIntervalSince1970: 1_800_000_000) }

/// The number typed into `form`'s field, its code asked for, then typed, and `confirm` tapped.
@MainActor
func enterPhone(on screen: Screen, form: String, confirm: String, backend: FakeAuthBackend, in row: Case) async {
    screen.type(typedNumber, into: "\(form).phone")
    await screen.settle()
    screen.activate(word(.phoneSendCode, in: row.language))
    await screen.settle(Settle { _ in backend.paths.contains("/sms/send") })
    screen.type(typedCode, into: "\(form).code")
    await screen.settle()
    screen.activate(confirm)
}

/// The China edition's sign-in (a phone number and its code, WeChat where installed, Sign in with
/// Apple) and the binding of a phone number, across `agent-xcode help render`'s matrix, the
/// counter's rows, on each platform (`agent-xcode help accounts`).
@MainActor
@Suite(.serialized)
struct AuthCnRenderTests {
    @Test(arguments: Case.all)
    func thePhoneNumberSignsInWithTheCodeTextedToIt(_ row: Case) async {
        let backend = FakeAuthBackend(bound: typedNumber)
        let account = Account(backend: appBackend, store: MemoryTokenStore(), network: backend.network, requiresPhone: true)
        let rendered = await render(
            "signin-phone-\(row.name)", size: row.size, style: row.style, into: pictures,
            interact: { screen in
                await enterPhone(
                    on: screen, form: "signIn", confirm: word(.phoneSignIn, in: row.language), backend: backend, in: row)
                await screen.settle(Settle { _ in account.state != .signedOut })
            },
            of: { shown(SignInScreen(account: account, methods: [.phone, .wechat, .apple], wechat: nil, now: stopped), in: row) })

        #expect(account.state == .signedIn(user: "u1", provider: "phone"))
        #expect(backend.paths == ["/sms/send", "/auth/phone"])
        #expect(backend.body(of: "/auth/phone") == ["command": "auth", "verb": "phone", "phone": typedNumber, "code": typedCode])
        // The wait before another code, counted down on the button that sent it.
        #expect(rendered.words.contains(word(.phoneResendIn(60), in: row.language)), "\(rendered.words)")
        #expect(
            Set(rendered.identifiers)
                == ["signIn.title", "signIn.body", "signIn.phone", "signIn.send", "signIn.code", "signIn.confirm", "signIn.apple"],
            "\(rendered.identified)")
        expectLaidOut(
            rendered, in: row.size, controls: [word(.phoneSignIn, in: row.language)], minimumControl: minimumControl,
            scrolls: true)
    }

    @Test(arguments: Case.all)
    func anAccountWithoutItsPhoneNumberBindsOneBeforeAnythingElse(_ row: Case) async {
        let backend = FakeAuthBackend()
        let account = Account(backend: appBackend, store: MemoryTokenStore(), network: backend.network, requiresPhone: true)
        await account.signIn(with: InstalledWeChat())
        #expect(account.state == .mustBindPhone(user: "u1", provider: "wechat"))
        let rendered = await render(
            "bind-phone-\(row.name)", size: row.size, style: row.style, into: pictures,
            interact: { screen in
                await enterPhone(
                    on: screen, form: "bindPhone", confirm: word(.bindPhone, in: row.language), backend: backend, in: row)
                await screen.settle(Settle { _ in !account.state.needsPhone })
            },
            of: { shown(BindPhoneScreen(account: account, now: stopped), in: row) })

        #expect(account.state == .signedIn(user: "u1", provider: "wechat"))
        #expect(backend.paths == ["/auth/wechat", "/sms/send", "/account/phone"])
        #expect(backend.body(of: "/account/phone") == ["command": "account", "verb": "phone", "phone": typedNumber, "code": typedCode])
        #expect(
            Set(rendered.identifiers)
                == [
                    "bindPhone.title", "bindPhone.body", "bindPhone.phone", "bindPhone.send", "bindPhone.code",
                    "bindPhone.confirm", "bindPhone.signOut",
                ],
            "\(rendered.identified)")
        expectLaidOut(
            rendered, in: row.size, controls: [word(.bindPhone, in: row.language), word(.signOut, in: row.language)],
            minimumControl: minimumControl, scrolls: true)
    }

    @Test(arguments: Case.all)
    func withoutWeChatInstalledTheSignInScreenOffersNone(_ row: Case) async {
        let account = Account(backend: appBackend, store: MemoryTokenStore(), network: FakeAuthBackend().network)
        // This edition's WeChat, if it links one, asked of the device: no simulator and no test
        // Mac has WeChat installed.
        #expect(appWeChat?.isInstalled != true)
        let rendered = await render(
            "signin-no-wechat-\(row.name)", size: row.size, style: row.style, into: pictures,
            of: { shown(SignInScreen(account: account, methods: [.phone, .wechat, .apple], wechat: appWeChat), in: row) })
        let installed = await render(
            "signin-wechat-\(row.name)", size: row.size, style: row.style, into: pictures,
            of: { shown(SignInScreen(account: account, methods: [.phone, .wechat, .apple], wechat: InstalledWeChat()), in: row) })

        #expect(rendered.identifiers.contains("signIn.wechat") == false, "\(rendered.identified)")
        #expect(rendered.says(word(.signInWeChat, in: row.language)) == false)
        #expect(installed.identifiers.contains("signIn.wechat"), "\(installed.identified)")
        expectLaidOut(installed, in: row.size, controls: [word(.signInWeChat, in: row.language)], minimumControl: minimumControl, scrolls: true)
    }
}
