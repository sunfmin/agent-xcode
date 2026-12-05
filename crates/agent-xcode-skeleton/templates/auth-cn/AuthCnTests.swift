import Foundation
import Synchronization
import Testing

@testable import {{Name}}Kit

// What `agent-xcode help accounts` holds of signing in with a phone number and WeChat, on the
// host, against the fake backend of AuthTests.swift: what each provider hands the backend, the
// wait before another code, and an account without its phone number reaching only the binding.

/// A session as the backend's login answers it with `phone` bound, or none (`null`).
func issued(_ access: String, _ refresh: String, phone: String?) -> String {
    let phone = phone.map { #""\#($0)""# } ?? "null"
    return #"{"user":"u1","access":"\#(access)","access_expires":1,"refresh":"\#(refresh)","refresh_expires":2,"phone":\#(phone)}"#
}

/// A clock a test moves by hand.
final class TestClock: Sendable {
    private let now = Mutex(Date(timeIntervalSince1970: 1_000_000))
    var read: @Sendable () -> Date { { self.now.withLock { $0 } } }
    func advance(_ seconds: TimeInterval) { now.withLock { $0 = $0.addingTimeInterval(seconds) } }
}

/// WeChat as a test has it: installed, answering `code`.
struct FakeWeChat: WeChatLogin {
    let name = "wechat"
    let code: String
    var isInstalled: Bool { true }
    func credential() async throws -> AuthCredential { AuthCredential(provider: name, fields: ["code": code]) }
    func handle(_ url: URL) -> Bool { false }
    func handle(_ activity: NSUserActivity) -> Bool { false }
}

@MainActor
@Test func aCodeIsTextedOnceThenTheProviderWaitsAsTheBackendSaid() async throws {
    let fake = FakeBackend { _ in (200, #"{"retry_after":60}"#) }
    let clock = TestClock()
    let phone = PhoneOTPProvider(client: AuthClient(backend: backend, store: MemoryTokenStore(), network: fake.network), now: clock.read)
    phone.phone = "+8613800000000"

    await phone.sendCode()
    await phone.sendCode()

    #expect(fake.requests(to: "/sms/send").map(body) == [["command": "sms", "verb": "send", "phone": "+8613800000000"]])
    #expect(phone.secondsLeft(at: clock.read()) == 60)
    #expect(phone.tooSoon == false)
    clock.advance(45)
    #expect(phone.secondsLeft(at: clock.read()) == 15)
    clock.advance(15)
    await phone.sendCode()
    #expect(fake.requests(to: "/sms/send").count == 2)
}

@MainActor
@Test func askingTooOftenSaysHowLongToWait() async throws {
    let network: Network = { request in
        let response = HTTPURLResponse(
            url: request.url!, statusCode: 429, httpVersion: nil, headerFields: ["Retry-After": "120"])!
        return (Data(#"{"error":"too many","faults":[{"code":"rate_limited"}]}"#.utf8), response)
    }
    let clock = TestClock()
    let phone = PhoneOTPProvider(client: AuthClient(backend: backend, store: MemoryTokenStore(), network: network), now: clock.read)
    phone.phone = "+8613800000000"

    await phone.sendCode()

    #expect(phone.tooSoon)
    #expect(phone.secondsLeft(at: clock.read()) == 120)
    #expect(phone.canSend == false)
}

@MainActor
@Test func eachProviderHandsTheBackendWhatItGot() async throws {
    let fake = FakeBackend { _ in (200, issued("a1", "r1", phone: "+8613800000000")) }
    let store = MemoryTokenStore()
    let account = Account(backend: backend, store: store, network: fake.network, requiresPhone: true)
    let phone = PhoneOTPProvider(client: account.client)
    phone.phone = "+8613800000000"
    phone.code = "123456"

    await account.signIn(with: phone)
    await account.signIn(with: FakeWeChat(code: "wx-code"))

    #expect(
        fake.requests(to: "/auth/phone").map(body)
            == [["command": "auth", "verb": "phone", "phone": "+8613800000000", "code": "123456"]])
    #expect(fake.requests(to: "/auth/wechat").map(body) == [["command": "auth", "verb": "wechat", "code": "wx-code"]])
    #expect(account.state == .signedIn(user: "u1", provider: "wechat"))
    #expect(try store.load()?.phone == "+8613800000000")
}

@MainActor
@Test func anAccountWithoutItsPhoneReachesOnlyTheBinding() async throws {
    let fake = FakeBackend { request in
        switch request.url?.path() {
        case "/auth/wechat": (200, issued("a1", "r1", phone: nil))
        case "/sms/send": (200, #"{"retry_after":60}"#)
        case "/account/phone": (200, #"{"phone":"+8613800000000"}"#)
        default: (200, "{}")
        }
    }
    let store = MemoryTokenStore()
    let account = Account(backend: backend, store: store, network: fake.network, requiresPhone: true)

    await account.signIn(with: FakeWeChat(code: "wx-code"))

    #expect(account.state == .mustBindPhone(user: "u1", provider: "wechat"))
    await #expect(throws: AuthFailure.phoneRequired) { try await account.client.send(notes) }
    #expect(fake.requests(to: "/notes/list").isEmpty)

    let phone = PhoneOTPProvider(client: account.client)
    phone.phone = "+8613800000000"
    await phone.sendCode()
    phone.code = "123456"
    await account.bindPhone(with: phone)

    #expect(
        fake.requests(to: "/account/phone").map(body)
            == [["command": "account", "verb": "phone", "phone": "+8613800000000", "code": "123456"]])
    #expect(bearer(fake.requests(to: "/account/phone")[0]) == "Bearer a1")
    #expect(account.state == .signedIn(user: "u1", provider: "wechat"))
    #expect(try store.load()?.phone == "+8613800000000")
    _ = try await account.client.send(notes)
    #expect(fake.requests(to: "/notes/list").count == 1)
}

@MainActor
@Test func whereNoPhoneIsRequiredAnAccountWithoutOneIsSignedIn() async throws {
    let fake = FakeBackend { _ in (200, issued("a1", "r1", phone: nil)) }
    let account = Account(backend: backend, store: MemoryTokenStore(), network: fake.network)

    await account.signIn(with: FakeWeChat(code: "wx-code"))

    #expect(account.state == .signedIn(user: "u1", provider: "wechat"))
    _ = try await account.client.send(notes)
    #expect(fake.requests(to: "/notes/list").count == 1)
}
